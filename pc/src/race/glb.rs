// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// The cars' models (race/cars/*.glb: the five in cars.json, CC-BY, credited as the page credits them — never any other
// car file), read here: glTF's binary container, its meshes squeezed by meshoptimizer (EXT_meshopt_compression: the
// vertex codec v0 and the index codec v1, decoded by the two small decoders below, written from meshoptimizer's own
// format), its positions and normals in short integers (KHR_mesh_quantization), its pictures in WebP (Windows' own
// decoder, WIC), its materials (KHR_texture_transform, clear coat, transmission, emissive strength). Then each car as
// the page prepares it (race/race.js): turned to face +z, brought to its real length, centred on the ground, its paint
// given a clear coat, its glass see-through, its lamps found by name (their glows put there; tail lights glowing brighter
// braking), its wheels found (by name, material or size) and put on pivots of their own: they turn, the front ones steer.
use serde_json::Value;

type M4 = [f32; 16]; // (column-major, as glTF)

fn mul(a: &M4, b: &M4) -> M4 {
    let mut o = [0f32; 16];
    for c in 0..4 {
        for r in 0..4 {
            o[c * 4 + r] = (0..4).map(|k| a[k * 4 + r] * b[c * 4 + k]).sum();
        }
    }
    o
}
const ID: M4 = [1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1.];
fn pt(m: &M4, p: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|r| m[r] * p[0] + m[4 + r] * p[1] + m[8 + r] * p[2] + m[12 + r])
}
fn trs(t: [f32; 3], q: [f32; 4], s: [f32; 3]) -> M4 {
    let [x, y, z, w] = q;
    let r = [
        [1. - 2. * (y * y + z * z), 2. * (x * y + z * w), 2. * (x * z - y * w)],
        [2. * (x * y - z * w), 1. - 2. * (x * x + z * z), 2. * (y * z + x * w)],
        [2. * (x * z + y * w), 2. * (y * z - x * w), 1. - 2. * (x * x + y * y)],
    ];
    [r[0][0] * s[0], r[0][1] * s[0], r[0][2] * s[0], 0., r[1][0] * s[1], r[1][1] * s[1], r[1][2] * s[1], 0., r[2][0] * s[2], r[2][1] * s[2], r[2][2] * s[2], 0., t[0], t[1], t[2], 1.]
}
// the 3 × 3's inverse transposed (normals), and its determinant (mirrored: the triangles' winding turned round)
fn normal_m(m: &M4) -> ([[f32; 3]; 3], f32) {
    let a = |r: usize, c: usize| m[c * 4 + r];
    let det = a(0, 0) * (a(1, 1) * a(2, 2) - a(1, 2) * a(2, 1)) - a(0, 1) * (a(1, 0) * a(2, 2) - a(1, 2) * a(2, 0)) + a(0, 2) * (a(1, 0) * a(2, 1) - a(1, 1) * a(2, 0));
    let cof = |r: usize, c: usize| {
        let (r1, r2, c1, c2) = ((r + 1) % 3, (r + 2) % 3, (c + 1) % 3, (c + 2) % 3);
        a(r1, c1) * a(r2, c2) - a(r1, c2) * a(r2, c1)
    };
    (std::array::from_fn(|r| std::array::from_fn(|c| cof(r, c))), det) // (the cofactors: the inverse transposed, times the determinant — normalised after)
}

// ---- meshoptimizer's codecs (decoding only)

fn vbyte(b: &[u8], at: &mut usize) -> u32 {
    let lead = b[*at];
    *at += 1;
    if lead < 128 {
        return lead as u32;
    }
    let (mut v, mut shift) = ((lead & 127) as u32, 7);
    for _ in 0..4 {
        let g = b[*at];
        *at += 1;
        v |= ((g & 127) as u32) << shift;
        shift += 7;
        if g < 128 {
            break;
        }
    }
    v
}

fn index_delta(b: &[u8], at: &mut usize, last: u32) -> u32 {
    let v = vbyte(b, at);
    last.wrapping_add((v >> 1) ^ 0u32.wrapping_sub(v & 1))
}

/// meshopt_decodeIndexBuffer: `count` indices (a multiple of 3), `size` bytes each (2 or 4), into `out`.
pub fn decode_index(out: &mut [u8], count: usize, size: usize, buf: &[u8]) -> Result<(), String> {
    if count % 3 != 0 || !(size == 2 || size == 4) || out.len() < count * size {
        return Err("triangles: wrong sizes".into());
    }
    if buf.len() < 1 + count / 3 + 16 {
        return Err("triangles: too short".into());
    }
    if buf[0] & 0xf0 != 0xe0 || buf[0] & 15 > 1 {
        return Err(format!("triangles: not meshoptimizer's (header {:#x})", buf[0]));
    }
    let fecmax = if buf[0] & 15 >= 1 { 13 } else { 15 };
    let (mut edge, mut vert) = ([[u32::MAX; 2]; 16], [u32::MAX; 16]);
    let (mut eo, mut vo, mut next, mut last) = (0usize, 0usize, 0u32, 0u32);
    let (mut code, mut data) = (1usize, 1 + count / 3);
    let end = buf.len() - 16;
    let aux = &buf[end..];
    let mut put = |i: usize, t: [u32; 3]| {
        for (k, v) in t.into_iter().enumerate() {
            let at = (i + k) * size;
            if size == 2 {
                out[at..at + 2].copy_from_slice(&(v as u16).to_le_bytes());
            } else {
                out[at..at + 4].copy_from_slice(&v.to_le_bytes());
            }
        }
    };
    let mut i = 0;
    while i < count {
        if data > end {
            return Err("triangles: ran out".into());
        }
        let ct = buf[code];
        code += 1;
        if ct < 0xf0 {
            let fe = (ct >> 4) as usize;
            let [a, b] = edge[eo.wrapping_sub(1 + fe) & 15];
            let fec = (ct & 15) as usize;
            let c;
            if fec < fecmax {
                let cf = vert[vo.wrapping_sub(1 + fec) & 15];
                c = if fec == 0 { next } else { cf };
                let f0 = (fec == 0) as usize;
                next += f0 as u32;
                vert[vo] = c;
                vo = (vo + f0) & 15;
            } else {
                c = if fec != 15 { last.wrapping_add((fec as i32 - (fec as i32 ^ 3)) as u32) } else { index_delta(buf, &mut data, last) };
                last = c;
                vert[vo] = c;
                vo = (vo + 1) & 15;
            }
            edge[eo] = [c, b];
            eo = (eo + 1) & 15;
            edge[eo] = [a, c];
            eo = (eo + 1) & 15;
            put(i, [a, b, c]);
        } else if ct < 0xfe {
            let ca = aux[(ct & 15) as usize];
            let (feb, fec) = ((ca >> 4) as usize, (ca & 15) as usize);
            let a = next;
            next += 1;
            let b = if feb == 0 { next } else { vert[vo.wrapping_sub(feb) & 15] };
            let f0b = (feb == 0) as u32;
            next += f0b;
            let c = if fec == 0 { next } else { vert[vo.wrapping_sub(fec) & 15] };
            let f0c = (fec == 0) as u32;
            next += f0c;
            put(i, [a, b, c]);
            vert[vo] = a;
            vo = (vo + 1) & 15;
            vert[vo] = b;
            vo = (vo + f0b as usize) & 15;
            vert[vo] = c;
            vo = (vo + f0c as usize) & 15;
            for e in [[b, a], [c, b], [a, c]] {
                edge[eo] = e;
                eo = (eo + 1) & 15;
            }
        } else {
            let ca = buf[data];
            data += 1;
            let fea = if ct == 0xfe { 0 } else { 15 };
            let (feb, fec) = ((ca >> 4) as usize, (ca & 15) as usize);
            if ca == 0 {
                next = 0;
            }
            let mut take = || {
                next += 1;
                next - 1
            };
            let mut a = if fea == 0 { take() } else { 0 };
            let mut b = if feb == 0 { take() } else { vert[vo.wrapping_sub(feb) & 15] };
            let mut c = if fec == 0 { take() } else { vert[vo.wrapping_sub(fec) & 15] };
            if fea == 15 {
                a = index_delta(buf, &mut data, last);
                last = a;
            }
            if feb == 15 {
                b = index_delta(buf, &mut data, last);
                last = b;
            }
            if fec == 15 {
                c = index_delta(buf, &mut data, last);
                last = c;
            }
            put(i, [a, b, c]);
            vert[vo] = a;
            vo = (vo + 1) & 15;
            vert[vo] = b;
            vo = (vo + (feb == 0 || feb == 15) as usize) & 15;
            vert[vo] = c;
            vo = (vo + (fec == 0 || fec == 15) as usize) & 15;
            for e in [[b, a], [c, b], [a, c]] {
                edge[eo] = e;
                eo = (eo + 1) & 15;
            }
        }
        i += 3;
    }
    if data != end {
        return Err("triangles: data left over".into());
    }
    Ok(())
}

fn byte_group(b: &[u8], data: usize, out: &mut [u8], bits: u8) -> usize {
    match bits {
        0 => {
            out[..16].fill(0);
            data
        }
        1 | 2 => {
            let w = if bits == 1 { 2 } else { 4 }; // (2 or 4 bits a value, the highest first; all ones: the value follows)
            let per = 8 / w;
            let mut var = data + 16 / per;
            for j in 0..16 / per {
                let byte = b[data + j];
                for s in 0..per {
                    let enc = (byte >> (8 - w * (s + 1))) & ((1 << w) - 1);
                    out[j * per + s] = if enc == (1 << w) - 1 {
                        var += 1;
                        b[var - 1]
                    } else {
                        enc
                    };
                }
            }
            var
        }
        _ => {
            out[..16].copy_from_slice(&b[data..data + 16]);
            data + 16
        }
    }
}

/// meshopt_decodeVertexBuffer (codec v0): `count` vertices `size` bytes each, into `out`.
pub fn decode_vertex(out: &mut [u8], count: usize, size: usize, buf: &[u8]) -> Result<(), String> {
    if size == 0 || size > 256 || size % 4 != 0 || out.len() < count * size {
        return Err("vertices: wrong sizes".into());
    }
    if buf.len() < 1 + size || buf[0] & 0xf0 != 0xa0 {
        return Err("vertices: not meshoptimizer's".into());
    }
    if buf[0] & 15 != 0 {
        return Err(format!("vertices: meshoptimizer's codec v{}: not built yet", buf[0] & 15));
    }
    let end = buf.len();
    let mut last = buf[end - size..].to_vec();
    let block = ((8192 / size) & !15).min(256);
    let (mut data, mut off) = (1usize, 0usize);
    let mut group = [0u8; 256];
    while off < count {
        let bs = (count - off).min(block);
        let aligned = (bs + 15) & !15;
        for k in 0..size {
            let head = (aligned / 16 + 3) / 4;
            if end - data < head {
                return Err("vertices: ran out".into());
            }
            let h = data;
            data += head;
            for i in (0..aligned).step_by(16) {
                if end - data < 24 {
                    return Err("vertices: ran out".into());
                }
                let g = i / 16;
                let bits = (buf[h + g / 4] >> ((g % 4) * 2)) & 3;
                data = byte_group(buf, data, &mut group[i..i + 16], bits);
            }
            let mut p = last[k];
            for (i, &g) in group.iter().enumerate().take(bs) {
                let v = (0u8.wrapping_sub(g & 1) ^ (g >> 1)).wrapping_add(p);
                out[(off + i) * size + k] = v;
                p = v;
            }
        }
        last.copy_from_slice(&out[(off + bs - 1) * size..(off + bs) * size]);
        off += bs;
    }
    if end - data != size.max(32) {
        return Err("vertices: data left over".into());
    }
    Ok(())
}

// ---- the container, its accessors and pictures

struct Gltf {
    j: Value,
    views: Vec<Vec<u8>>,
}

fn num(v: &Value, d: f64) -> f32 {
    v.as_f64().unwrap_or(d) as f32
}

impl Gltf {
    fn open(b: &[u8]) -> Result<Gltf, String> {
        if b.len() < 20 || &b[0..4] != b"glTF" {
            return Err("not a glTF binary".into());
        }
        let u32le = |at: usize| u32::from_le_bytes(b[at..at + 4].try_into().unwrap()) as usize;
        let jl = u32le(12);
        let j: Value = serde_json::from_slice(&b[20..20 + jl]).map_err(|e| e.to_string())?;
        let bin = if b.len() >= 28 + jl { &b[28 + jl..(28 + jl + u32le(20 + jl)).min(b.len())] } else { &[][..] };
        let mut views = Vec::new();
        for v in j["bufferViews"].as_array().cloned().unwrap_or_default() {
            let m = &v["extensions"]["EXT_meshopt_compression"];
            if m.is_object() {
                let (off, len, stride, count) = (m["byteOffset"].as_u64().unwrap_or(0) as usize, m["byteLength"].as_u64().unwrap_or(0) as usize, m["byteStride"].as_u64().unwrap_or(0) as usize, m["count"].as_u64().unwrap_or(0) as usize);
                let src = bin.get(off..off + len).ok_or("a squeezed part past the file's end")?;
                if m["filter"].as_str().is_some_and(|f| f != "NONE") {
                    return Err(format!("meshoptimizer's {} filter: not built yet", m["filter"]));
                }
                let mut out = vec![0u8; stride * count];
                match m["mode"].as_str().unwrap_or("") {
                    "ATTRIBUTES" => decode_vertex(&mut out, count, stride, src)?,
                    "TRIANGLES" => decode_index(&mut out, count, stride, src)?,
                    x => return Err(format!("meshoptimizer's {x} mode: not built yet")),
                }
                views.push(out);
            } else {
                let (off, len) = (v["byteOffset"].as_u64().unwrap_or(0) as usize, v["byteLength"].as_u64().unwrap_or(0) as usize);
                views.push(if v["buffer"].as_u64().unwrap_or(0) == 0 { bin.get(off..off + len).map(|s| s.to_vec()).unwrap_or_default() } else { Vec::new() });
            }
        }
        Ok(Gltf { j, views })
    }

    // an accessor's values as floats (normalised integers to -1..1 / 0..1), `n` a value
    fn read(&self, a: usize) -> Result<(Vec<f32>, usize), String> {
        let ac = &self.j["accessors"][a];
        if ac.get("sparse").is_some() {
            return Err("sparse accessors: not built yet".into());
        }
        let n = match ac["type"].as_str().unwrap_or("") {
            "SCALAR" => 1,
            "VEC2" => 2,
            "VEC3" => 3,
            "VEC4" => 4,
            t => return Err(format!("{t} accessors: not built yet")),
        };
        let (ct, norm, count) = (ac["componentType"].as_u64().unwrap_or(5126), ac["normalized"].as_bool().unwrap_or(false), ac["count"].as_u64().unwrap_or(0) as usize);
        let cs = match ct {
            5120 | 5121 => 1,
            5122 | 5123 => 2,
            _ => 4,
        };
        let bv = ac["bufferView"].as_u64().ok_or("an accessor without data")? as usize;
        let view = &self.views[bv];
        let stride = self.j["bufferViews"][bv]["byteStride"].as_u64().map_or(n * cs, |s| s as usize);
        let base = ac["byteOffset"].as_u64().unwrap_or(0) as usize;
        let mut out = Vec::with_capacity(count * n);
        for i in 0..count {
            for k in 0..n {
                let at = base + i * stride + k * cs;
                let b = view.get(at..at + cs).ok_or("an accessor past its data")?;
                let v = match ct {
                    5120 => {
                        let x = b[0] as i8 as f32;
                        if norm { (x / 127.).max(-1.) } else { x }
                    }
                    5121 => b[0] as f32 / if norm { 255. } else { 1. },
                    5122 => {
                        let x = i16::from_le_bytes([b[0], b[1]]) as f32;
                        if norm { (x / 32767.).max(-1.) } else { x }
                    }
                    5123 => u16::from_le_bytes([b[0], b[1]]) as f32 / if norm { 65535. } else { 1. },
                    5125 => u32::from_le_bytes(b.try_into().unwrap()) as f32,
                    _ => f32::from_le_bytes(b.try_into().unwrap()),
                };
                out.push(v);
            }
        }
        Ok((out, n))
    }

    fn indices(&self, a: usize) -> Result<Vec<u32>, String> {
        let ac = &self.j["accessors"][a];
        let (ct, count) = (ac["componentType"].as_u64().unwrap_or(5125), ac["count"].as_u64().unwrap_or(0) as usize);
        let bv = ac["bufferView"].as_u64().ok_or("indices without data")? as usize;
        let (view, base) = (&self.views[bv], ac["byteOffset"].as_u64().unwrap_or(0) as usize);
        let cs = match ct {
            5121 => 1,
            5123 => 2,
            _ => 4,
        };
        (0..count)
            .map(|i| {
                let b = view.get(base + i * cs..base + i * cs + cs).ok_or("indices past their data")?;
                Ok(match cs {
                    1 => b[0] as u32,
                    2 => u16::from_le_bytes([b[0], b[1]]) as u32,
                    _ => u32::from_le_bytes(b.try_into().unwrap()),
                })
            })
            .collect()
    }
}

/// A picture, decoded: w × h RGBA (not premultiplied).
pub struct Tex {
    pub w: u32,
    pub h: u32,
    pub rgba: Vec<u8>,
    pub srgb: bool,
}

/// A WebP (or PNG, JPEG) picture decoded by Windows' own decoder (WIC).
#[cfg(windows)]
pub fn picture(b: &[u8]) -> Result<(u32, u32, Vec<u8>), String> {
    use windows::Win32::Graphics::Imaging::*;
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED); // (once a thread: again is harmless)
        let go = || -> windows::core::Result<(u32, u32, Vec<u8>)> {
            let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
            let st = wic.CreateStream()?;
            st.InitializeFromMemory(b)?;
            let dec = wic.CreateDecoderFromStream(&st, std::ptr::null(), WICDecodeMetadataCacheOnDemand)?;
            let fr = dec.GetFrame(0)?;
            let cv = wic.CreateFormatConverter()?;
            cv.Initialize(&fr, &GUID_WICPixelFormat32bppRGBA, WICBitmapDitherTypeNone, None, 0., WICBitmapPaletteTypeCustom)?;
            let (mut w, mut h) = (0u32, 0u32);
            cv.GetSize(&mut w, &mut h)?;
            let mut px = vec![0u8; (w * h * 4) as usize];
            cv.CopyPixels(std::ptr::null(), w * 4, &mut px)?;
            Ok((w, h, px))
        };
        go().map_err(|e| format!("a picture Windows couldn't open ({})", e.message()))
    }
}
#[cfg(not(windows))]
pub fn picture(b: &[u8]) -> Result<(u32, u32, Vec<u8>), String> {
    // ponytail: PNG and JPEG by the image crate; WebP through Windows' decoder only — elsewhere those cars are drawn in
    // their materials' colours (no WebP reader in the build)
    let i = image::load_from_memory(b).map_err(|e| format!("a picture that couldn't be opened here ({e})"))?.into_rgba8();
    Ok((i.width(), i.height(), i.into_raw()))
}

// ---- the car as the page prepares it

/// A vertex of a car: where (on the car, or round its wheel's middle), its normal, its picture place.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct CV {
    pub p: [f32; 3],
    pub n: [f32; 3],
    pub uv: [f32; 2],
}

/// A material: its colour (and see-through), metal and roughness, clear coat, what it gives off; its pictures (which,
/// and the place's transform: three.js's, u' = sx(cu + sv) + tx, v' = sy(-su + cv) + ty), how it's drawn.
#[derive(Clone)]
pub struct Mat {
    pub name: String,
    pub base: [f32; 4],
    pub emissive: [f32; 3],
    pub metal: f32,
    pub rough: f32,
    pub clearcoat: f32,
    pub cc_rough: f32,
    pub normal: f32,
    pub spec: f32, // (KHR_materials_specular's strength: how much a dielectric shines; 1 but for some parts)
    pub tex: [Option<(usize, [f32; 6])>; 4], // (colour, metal/roughness, normal, glow)
    pub blend: bool,
    pub double: bool,
    pub paint: bool, // (its paint: a twin's own colour, without the picture)
    pub rear: bool,  // (a tail light: brighter braking)
}

/// The meshes of a car drawn with one material on one piece (the body, or a wheel): a range of its indices.
pub struct Part {
    pub mat: usize,
    pub wheel: Option<usize>,
    pub first: u32,
    pub count: u32,
}

pub struct Wheel {
    pub mid: [f32; 3],
    pub front: bool,
    pub r: f32,
}

/// A car, ready to draw: its shape on the car (metres, +z forward, on the ground), what it's made of, where its lamps
/// and wheels are, and how big it is.
pub struct Model {
    pub name: String,
    pub verts: Vec<CV>,
    pub idx: Vec<u32>,
    pub parts: Vec<Part>,
    pub mats: Vec<Mat>,
    pub texs: Vec<Tex>,
    pub wheels: Vec<Wheel>,
    pub lamps: Vec<([f32; 3], bool)>, // (each glow, and whether it's at the front)
    pub len: f32,
    pub wid: f32,
    pub hgt: f32,
}

// the page's patterns (case aside: the names are lowered first): `.?` any one letter or none, `x?` that one or none,
// `(abc)?` that or nothing, `|` either
fn find(hay: &str, pat: &str) -> bool {
    fn m(p: &[u8], h: &[u8]) -> bool {
        match p {
            [] => true,
            [b'(', ..] => {
                let e = p.iter().position(|&c| c == b')').unwrap_or(p.len() - 1);
                let (g, rest) = (&p[1..e], &p[e + 1..]);
                if rest.first() == Some(&b'?') {
                    (h.starts_with(g) && m(&rest[1..], &h[g.len()..])) || m(&rest[1..], h)
                } else {
                    h.starts_with(g) && m(rest, &h[g.len()..])
                }
            }
            [c, b'?', rest @ ..] => (!h.is_empty() && (*c == b'.' || h[0] == *c) && m(rest, &h[1..])) || m(rest, h),
            [c, rest @ ..] => !h.is_empty() && (*c == b'.' || h[0] == *c) && m(rest, &h[1..]),
        }
    }
    let h = hay.to_ascii_lowercase();
    pat.split('|').any(|alt| (0..=h.len()).any(|i| m(alt.as_bytes(), &h.as_bytes()[i..])))
}
const FRONT: &str = "head|front.?l(igh)?t|drl|xenon|hd.?light|lightemissivewhite|emitter|lamp.?f|lgt_f";
const REAR: &str = "tail.?l|rear.?l(igh)?t|brake.?l|stop.?l|red.?l(igh)?t|glassred|emission.?red|lamp.?r|lgt_r";
const PAINT: &str = "paint|carross|colou?red|livery|body_?paint|carpaint";

// three.js's names for objects: spaces to underscores, [ ] . : / taken out
fn sanitize(s: &str) -> String {
    s.chars().filter(|c| !"[].:/".contains(*c)).map(|c| if c.is_whitespace() { '_' } else { c }).collect()
}

/// A primitive: its local box, its triangles' data, its material.
struct Prim {
    pos: Vec<[f32; 3]>,
    nrm: Vec<[f32; 3]>,
    uv: Vec<[f32; 2]>,
    idx: Vec<u32>,
    mat: usize,
    lo: [f32; 3],
    hi: [f32; 3],
}
struct Node {
    name: String,
    prims: Vec<usize>,
    kids: Vec<usize>,
    world: M4,
    parent: Option<usize>,
}

fn texinfo(j: &Value, t: &Value) -> Option<(usize, [f32; 6])> {
    let ti = t["index"].as_u64()? as usize;
    let tex = &j["textures"][ti];
    let src = tex["extensions"]["EXT_texture_webp"]["source"].as_u64().or_else(|| tex["source"].as_u64())? as usize;
    let tr = &t["extensions"]["KHR_texture_transform"];
    let (o, s, r) = (&tr["offset"], &tr["scale"], num(&tr["rotation"], 0.));
    Some((src, [num(&o[0], 0.), num(&o[1], 0.), num(&s[0], 1.), num(&s[1], 1.), r.cos(), r.sin()]))
}

/// A car model from its GLB bytes, as the page prepares it: `len` its real length (cars.json).
pub fn model(name: &str, b: &[u8], len: f32) -> Result<Model, String> {
    let g = Gltf::open(b)?;
    let j = &g.j;
    // its materials
    let mut mats: Vec<Mat> = Vec::new();
    let mut physical = Vec::new();
    let mut transmission = Vec::new();
    for m in j["materials"].as_array().cloned().unwrap_or_default() {
        let p = &m["pbrMetallicRoughness"];
        let e = &m["extensions"];
        let bc = &p["baseColorFactor"];
        let ef = &m["emissiveFactor"];
        let strength = num(&e["KHR_materials_emissive_strength"]["emissiveStrength"], 1.);
        physical.push(e.get("KHR_materials_clearcoat").is_some() || e.get("KHR_materials_transmission").is_some() || e.get("KHR_materials_specular").is_some());
        transmission.push(num(&e["KHR_materials_transmission"]["transmissionFactor"], 0.));
        mats.push(Mat {
            name: m["name"].as_str().unwrap_or("").to_string(),
            base: [num(&bc[0], 1.), num(&bc[1], 1.), num(&bc[2], 1.), num(&bc[3], 1.)],
            emissive: [num(&ef[0], 0.) * strength, num(&ef[1], 0.) * strength, num(&ef[2], 0.) * strength],
            metal: num(&p["metallicFactor"], 1.),
            rough: num(&p["roughnessFactor"], 1.),
            clearcoat: num(&e["KHR_materials_clearcoat"]["clearcoatFactor"], 0.),
            cc_rough: num(&e["KHR_materials_clearcoat"]["clearcoatRoughnessFactor"], 0.),
            normal: num(&m["normalTexture"]["scale"], 1.),
            spec: num(&e["KHR_materials_specular"]["specularFactor"], 1.),
            tex: [texinfo(j, &p["baseColorTexture"]), texinfo(j, &p["metallicRoughnessTexture"]), texinfo(j, &m["normalTexture"]), texinfo(j, &m["emissiveTexture"])],
            blend: m["alphaMode"].as_str() == Some("BLEND"),
            double: m["doubleSided"].as_bool().unwrap_or(false),
            paint: false,
            rear: false,
        });
    }
    if mats.is_empty() {
        mats.push(Mat { name: String::new(), base: [1.; 4], emissive: [0.; 3], metal: 1., rough: 1., clearcoat: 0., cc_rough: 0., normal: 1., spec: 1., tex: [None; 4], blend: false, double: false, paint: false, rear: false });
        physical.push(false);
        transmission.push(0.);
    }
    let default_mat = mats.len() - 1;
    // its meshes' primitives
    let mut prims: Vec<Prim> = Vec::new();
    let mut mesh_prims: Vec<Vec<usize>> = Vec::new();
    for mesh in j["meshes"].as_array().cloned().unwrap_or_default() {
        let mut list = Vec::new();
        for p in mesh["primitives"].as_array().cloned().unwrap_or_default() {
            if p["mode"].as_u64().unwrap_or(4) != 4 {
                continue; // (lines and points: not a car's paint)
            }
            let at = &p["attributes"];
            let Some(pa) = at["POSITION"].as_u64() else { continue };
            let (pos, _) = g.read(pa as usize)?;
            let pos: Vec<[f32; 3]> = pos.chunks_exact(3).map(|c| [c[0], c[1], c[2]]).collect();
            let nrm: Vec<[f32; 3]> = match at["NORMAL"].as_u64() {
                Some(a) => g.read(a as usize)?.0.chunks_exact(3).map(|c| [c[0], c[1], c[2]]).collect(),
                None => vec![[0., 1., 0.]; pos.len()],
            };
            let uv: Vec<[f32; 2]> = match at["TEXCOORD_0"].as_u64() {
                Some(a) => g.read(a as usize)?.0.chunks_exact(2).map(|c| [c[0], c[1]]).collect(),
                None => vec![[0., 0.]; pos.len()],
            };
            let idx = match p["indices"].as_u64() {
                Some(a) => g.indices(a as usize)?,
                None => (0..pos.len() as u32).collect(),
            };
            let (lo, hi) = pos.iter().fold(([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]), |(l, h), p| (std::array::from_fn(|k| l[k].min(p[k])), std::array::from_fn(|k| h[k].max(p[k]))));
            list.push(prims.len());
            prims.push(Prim { pos, nrm, uv, idx, mat: p["material"].as_u64().map_or(default_mat, |m| m as usize), lo, hi });
        }
        mesh_prims.push(list);
    }
    // its nodes, their places in the scene
    let jn = j["nodes"].as_array().cloned().unwrap_or_default();
    let mut nodes: Vec<Node> = jn
        .iter()
        .map(|n| {
            let mesh = n["mesh"].as_u64().map(|m| m as usize);
            let name = n["name"].as_str().map(sanitize).or_else(|| mesh.map(|m| sanitize(&j["meshes"][m]["name"].as_str().map(str::to_string).unwrap_or_else(|| format!("mesh_{m}"))))).unwrap_or_default();
            Node { name, prims: mesh.and_then(|m| mesh_prims.get(m).cloned()).unwrap_or_default(), kids: n["children"].as_array().map(|c| c.iter().filter_map(|k| k.as_u64().map(|k| k as usize)).collect()).unwrap_or_default(), world: ID, parent: None }
        })
        .collect();
    let local = |n: &Value| -> M4 {
        if let Some(m) = n["matrix"].as_array().filter(|m| m.len() == 16) {
            return std::array::from_fn(|k| num(&m[k], 0.));
        }
        let (t, r, s) = (&n["translation"], &n["rotation"], &n["scale"]);
        trs([num(&t[0], 0.), num(&t[1], 0.), num(&t[2], 0.)], [num(&r[0], 0.), num(&r[1], 0.), num(&r[2], 0.), num(&r[3], 1.)], [num(&s[0], 1.), num(&s[1], 1.), num(&s[2], 1.)])
    };
    let scene = j["scene"].as_u64().unwrap_or(0) as usize;
    let roots: Vec<usize> = j["scenes"][scene]["nodes"].as_array().map(|r| r.iter().filter_map(|k| k.as_u64().map(|k| k as usize)).collect()).unwrap_or_else(|| (0..nodes.len()).collect());
    // (each node in the order three.js's traverse meets them: itself, then its children)
    let mut order = Vec::new();
    let mut stack: Vec<(usize, M4, Option<usize>)> = roots.iter().rev().map(|&r| (r, ID, None)).collect();
    while let Some((i, parent_m, parent)) = stack.pop() {
        if i >= nodes.len() || order.contains(&i) {
            continue;
        }
        let w = mul(&parent_m, &local(&jn[i]));
        nodes[i].world = w;
        nodes[i].parent = parent;
        order.push(i);
        for &k in nodes[i].kids.clone().iter().rev() {
            stack.push((k, w, Some(i)));
        }
    }
    // its box (three.js's: each mesh's own box, its corners carried into the scene), turned to face +z, brought to its
    // length, centred, on the ground
    let bounds = |m: &M4, of: &mut dyn Iterator<Item = usize>| {
        let (mut lo, mut hi) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
        for i in of {
            let wm = mul(m, &nodes[i].world);
            for &p in &nodes[i].prims {
                let (a, b) = (prims[p].lo, prims[p].hi);
                for c in 0..8 {
                    let q = pt(&wm, [if c & 1 == 0 { a[0] } else { b[0] }, if c & 2 == 0 { a[1] } else { b[1] }, if c & 4 == 0 { a[2] } else { b[2] }]);
                    for k in 0..3 {
                        lo[k] = lo[k].min(q[k]);
                        hi[k] = hi[k].max(q[k]);
                    }
                }
            }
        }
        (lo, hi)
    };
    let (lo, hi) = bounds(&ID, &mut order.iter().copied());
    if !lo[0].is_finite() {
        return Err("no meshes".into());
    }
    let turn = if hi[0] - lo[0] > hi[2] - lo[2] { trs([0.; 3], [0., (std::f32::consts::FRAC_PI_4).sin(), 0., (std::f32::consts::FRAC_PI_4).cos()], [1.; 3]) } else { ID };
    // and turned round if its front is then behind: its head lamps' end (by their names) is the front, else the end away
    // from its tail lamps (a model drawn facing the other way drove backwards, 20 Dec)
    let (lo, hi) = bounds(&turn, &mut order.iter().copied());
    let lamp_z = |pat: &str, not: &str| -> Option<f32> {
        let z: Vec<f32> = order
            .iter()
            .filter(|&&i| {
                nodes[i].prims.iter().any(|&p| {
                    let label = format!("{} {}", mats[prims[p].mat.min(mats.len() - 1)].name, nodes[i].name);
                    find(&label, pat) && !find(&label, not) && !find(&label, "int|interior")
                })
            })
            .map(|&i| {
                let (a, b) = bounds(&turn, &mut std::iter::once(i));
                (a[2] + b[2]) / 2.
            })
            .collect();
        (!z.is_empty()).then(|| z.iter().sum::<f32>() / z.len() as f32)
    };
    let mid = (lo[2] + hi[2]) / 2.;
    let back = match (lamp_z(FRONT, "int|interior"), lamp_z(REAR, FRONT)) {
        (Some(f), Some(r)) => f < r,
        (Some(f), None) => f < mid,
        (None, Some(r)) => r > mid,
        _ => false,
    };
    let turn = if back { mul(&trs([0.; 3], [0., 1., 0., 0.], [1.; 3]), &turn) } else { turn };
    let (lo, hi) = bounds(&turn, &mut order.iter().copied());
    let sc = len / (hi[2] - lo[2]);
    let inner = mul(&trs([-(lo[0] + hi[0]) / 2. * sc, -lo[1] * sc, -(lo[2] + hi[2]) / 2. * sc], [0., 0., 0., 1.], [sc; 3]), &turn);
    let (wid, hgt) = ((hi[0] - lo[0]) * sc, (hi[1] - lo[1]) * sc);
    let car = |i: usize| mul(&inner, &nodes[i].world);
    let subtree = |a: usize| -> Vec<usize> {
        let mut out = vec![a];
        let mut k = 0;
        while k < out.len() {
            out.extend(nodes[out[k]].kids.iter().copied().filter(|c| *c < nodes.len()));
            k += 1;
        }
        out
    };
    let is_in = |o: usize, a: usize| {
        let mut p = nodes[o].parent;
        while let Some(x) = p {
            if x == a {
                return true;
            }
            p = nodes[x].parent;
        }
        false
    };
    let boxed = |i: usize| bounds(&inner, &mut subtree(i).into_iter());

    // its wheels (named so, or drawn in a tyre's or a rim's material, and a wheel's size): each on a pivot at its middle
    let mut wheels: Vec<usize> = Vec::new();
    for &o in &order {
        if wheels.iter().any(|&w| is_in(o, w)) {
            continue;
        }
        let named = find(&nodes[o].name, "wheel|tyre|tire|rim") && !find(&nodes[o].name, "steer|arch|well|cover|spare|controller");
        let drawn = nodes[o].prims.iter().any(|&p| {
            let n = &mats[prims[p].mat.min(mats.len() - 1)].name;
            find(n, "tyre|tire|rim|wheel") && !find(n, "steer")
        });
        if !named && !drawn {
            continue;
        }
        let (a, b) = boxed(o);
        let (size, mid) = ([b[0] - a[0], b[1] - a[1], b[2] - a[2]], [(a[0] + b[0]) / 2., (a[1] + b[1]) / 2., (a[2] + b[2]) / 2.]);
        if size[1] > 0.25 && size[1] < 1.2 && size[2] < 1.2 && size[0] < 0.8 && mid[1] < 0.65 && mid[2].abs() > len * 0.18 {
            wheels.push(o);
        }
    }
    if wheels.len() < 4 {
        for &o in &order {
            if nodes[o].prims.is_empty() || wheels.iter().any(|&w| w == o || is_in(o, w)) {
                continue;
            }
            let (a, b) = boxed(o);
            let (sz, mid) = ([b[0] - a[0], b[1] - a[1], b[2] - a[2]], [(a[0] + b[0]) / 2., (a[1] + b[1]) / 2., (a[2] + b[2]) / 2.]);
            if sz[1] > 0.45 && sz[1] < 0.9 && (sz[1] - sz[2]).abs() < 0.1 && sz[0] > 0.12 && sz[0] < 0.45 && mid[1] < 0.5 && mid[0].abs() > wid * 0.28 && mid[2].abs() > len * 0.2 {
                wheels.push(o);
            }
        }
    }
    let wheel_info: Vec<Wheel> = wheels
        .iter()
        .map(|&o| {
            let (a, b) = boxed(o);
            let mid = [(a[0] + b[0]) / 2., (a[1] + b[1]) / 2., (a[2] + b[2]) / 2.];
            Wheel { mid, front: mid[2] > 0., r: ((b[1] - a[1]) / 2.).max(0.2) }
        })
        .collect();
    let wheel_of = |o: usize| wheels.iter().position(|&w| w == o || is_in(o, w));

    // its paint (a clear coat over it), its glass (see-through), its lamps
    let mut coat: Vec<Option<usize>> = vec![None; mats.len()];
    let (mut front, mut rear) = (Vec::new(), Vec::new());
    for &i in &order {
        for &p in &nodes[i].prims {
            let mi = prims[p].mat.min(mats.len() - 1);
            let label = format!("{} {}", mats[mi].name, nodes[i].name);
            let glassy = find(&mats[mi].name, "glass|window|windscreen");
            if transmission[mi] > 0. || glassy && mats[mi].base[3] < 1. {
                transmission[mi] = 0.;
                mats[mi].blend = true;
                mats[mi].base[3] = mats[mi].base[3].min(0.35);
            }
            // (not a wheel's: one model draws a part of each wheel in its tail lights' material)
            let inside = find(&label, "int|interior") || wheel_of(i).is_some();
            if find(&label, FRONT) && !inside {
                front.push(i);
            } else if find(&label, REAR) && !inside {
                rear.push(i);
                mats[mi].rear = true;
            }
            if find(&mats[mi].name, PAINT) && coat[mi].is_none() {
                let mut c = mats[mi].clone();
                if !physical[mi] {
                    // (a new physical material: the picture and maps kept, metal and roughness capped, a clear coat)
                    c = Mat { metal: c.metal.min(0.7), rough: c.rough.min(0.4), clearcoat: 1., cc_rough: 0.04, emissive: [0.; 3], blend: false, double: false, normal: 1., spec: 1., base: [c.base[0], c.base[1], c.base[2], 1.], tex: [c.tex[0], c.tex[1], c.tex[2], None], ..c };
                }
                c.paint = true;
                c.rear = false;
                coat[mi] = Some(mats.len());
                mats.push(c);
            }
        }
    }
    let spots = |list: &[usize], z: f32| -> Vec<[f32; 3]> {
        let (mut l, mut r) = (Vec::new(), Vec::new());
        for &o in list {
            let (a, b) = boxed(o);
            let c = [(a[0] + b[0]) / 2., (a[1] + b[1]) / 2., (a[2] + b[2]) / 2.];
            if c[0].abs() < wid * 0.65 && c[2].signum() == z.signum() {
                if c[0] > 0. { l.push(c) } else { r.push(c) }
            }
        }
        let avg = |a: &[[f32; 3]]| -> [f32; 3] { std::array::from_fn(|k| a.iter().map(|p| p[k]).sum::<f32>() / a.len() as f32) };
        if !l.is_empty() && !r.is_empty() {
            vec![avg(&l), avg(&r)]
        } else {
            let y = hgt * if z > 0. { 0.45 } else { 0.55 };
            vec![[wid / 2. - 0.28, y, z], [-(wid / 2. - 0.28), y, z]]
        }
    };
    let mut lamps: Vec<([f32; 3], bool)> = spots(&front, len / 2. - 0.1).into_iter().map(|p| ([p[0], p[1], p[2] + 0.08], true)).collect();
    lamps.extend(spots(&rear, -len / 2. + 0.05).into_iter().map(|p| ([p[0], p[1], p[2] - 0.06], false)));


    // its shape on the car: one range of triangles for each piece (body or wheel) and material
    let mut groups: std::collections::BTreeMap<(Option<usize>, usize), (Vec<CV>, Vec<u32>)> = Default::default();
    let mut unlit = std::collections::HashMap::new();
    for &i in &order {
        if nodes[i].prims.is_empty() {
            continue;
        }
        let m = car(i);
        let (nm, det) = normal_m(&m);
        let wheel = wheel_of(i);
        let at = wheel.map_or([0.; 3], |w| wheel_info[w].mid);
        for &p in &nodes[i].prims {
            let pr = &prims[p];
            let mi = pr.mat.min(coat.len() - 1);
            let mut mi = coat[mi].unwrap_or(mi);
            if wheel.is_some() && mats[mi].rear {
                // (a wheel drawn in a tail light's material: a copy of it that never lights)
                mi = *unlit.entry(mi).or_insert_with(|| {
                    mats.push(Mat { rear: false, emissive: [0.; 3], tex: [mats[mi].tex[0], mats[mi].tex[1], mats[mi].tex[2], None], ..mats[mi].clone() });
                    mats.len() - 1
                });
            }
            let (v, ix) = groups.entry((wheel, mi)).or_default();
            let base = v.len() as u32;
            for k in 0..pr.pos.len() {
                let q = pt(&m, pr.pos[k]);
                let n = pr.nrm[k];
                let nn = super::world::norm(std::array::from_fn(|r| nm[r][0] * n[0] + nm[r][1] * n[1] + nm[r][2] * n[2]));
                let nn = if det < 0. { [-nn[0], -nn[1], -nn[2]] } else { nn };
                v.push(CV { p: [q[0] - at[0], q[1] - at[1], q[2] - at[2]], n: nn, uv: pr.uv[k] });
            }
            for t in pr.idx.chunks_exact(3) {
                if det < 0. {
                    ix.extend([base + t[0], base + t[2], base + t[1]]);
                } else {
                    ix.extend([base + t[0], base + t[1], base + t[2]]);
                }
            }
        }
    }
    let (mut verts, mut idx, mut parts) = (Vec::new(), Vec::new(), Vec::new());
    for ((wheel, mat), (v, ix)) in groups {
        let base = verts.len() as u32;
        parts.push(Part { mat, wheel, first: idx.len() as u32, count: ix.len() as u32 });
        verts.extend(v);
        idx.extend(ix.into_iter().map(|k| k + base));
    }
    // its pictures (the colour and glow ones as colours; the others as amounts)
    let mut srgb = vec![false; j["images"].as_array().map_or(0, |a| a.len())];
    for m in &mats {
        for (k, t) in m.tex.iter().enumerate() {
            if let Some((s, _)) = t {
                if (k == 0 || k == 3) && *s < srgb.len() {
                    srgb[*s] = true;
                }
            }
        }
    }
    let mut texs = Vec::new();
    for (i, im) in j["images"].as_array().cloned().unwrap_or_default().iter().enumerate() {
        let bytes = im["bufferView"].as_u64().and_then(|v| g.views.get(v as usize)).ok_or("a picture outside the file")?;
        let (w, h, rgba) = picture(bytes).unwrap_or((1, 1, vec![255; 4])); // (a picture that won't open: plain white, the material's colour alone)
        texs.push(Tex { w, h, rgba, srgb: srgb[i] });
    }
    Ok(Model { name: name.into(), verts, idx, parts, mats, texs, wheels: wheel_info, lamps, len, wid, hgt })
}

/// The page's stand-in (tests only, before any car's come: a box with wheels), prepared as a model is.
#[cfg(test)]
pub fn stand_in() -> Model {
    let mut verts = Vec::new();
    let mut idx = Vec::new();
    let mut parts = Vec::new();
    let mut add = |v: Vec<CV>, t: Vec<u32>, mat: usize, wheel: Option<usize>, verts: &mut Vec<CV>, idx: &mut Vec<u32>| {
        let base = verts.len() as u32;
        parts.push(Part { mat, wheel, first: idx.len() as u32, count: t.len() as u32 });
        verts.extend(v);
        idx.extend(t.into_iter().map(|k| k + base));
    };
    let cuboid = |w: f32, h: f32, d: f32, at: [f32; 3]| {
        let mut v = Vec::new();
        let mut t = Vec::new();
        for (n, u, vv) in [([1f32, 0., 0.], [0f32, 0., -1.], [0f32, 1., 0.]), ([-1., 0., 0.], [0., 0., 1.], [0., 1., 0.]), ([0., 1., 0.], [1., 0., 0.], [0., 0., -1.]), ([0., -1., 0.], [1., 0., 0.], [0., 0., 1.]), ([0., 0., 1.], [1., 0., 0.], [0., 1., 0.]), ([0., 0., -1.], [-1., 0., 0.], [0., 1., 0.])] {
            let b = v.len() as u32;
            let e = [w / 2., h / 2., d / 2.];
            let ext = |a: [f32; 3]| (a[0] * e[0]).abs() + (a[1] * e[1]).abs() + (a[2] * e[2]).abs();
            let (cn, cu, cv) = (ext(n), ext(u), ext(vv));
            for (su, sv) in [(-1f32, -1f32), (1., -1.), (1., 1.), (-1., 1.)] {
                v.push(CV { p: std::array::from_fn(|k| at[k] + n[k] * cn + u[k] * cu * su + vv[k] * cv * sv), n, uv: [0.; 2] });
            }
            t.extend([b, b + 1, b + 2, b, b + 2, b + 3]);
        }
        (v, t)
    };
    let (v, t) = cuboid(1.9, 0.7, 4.5, [0., 0.6, 0.]);
    add(v, t, 0, None, &mut verts, &mut idx);
    let (v, t) = cuboid(1.6, 0.5, 2., [0., 1.15, -0.3]);
    add(v, t, 0, None, &mut verts, &mut idx);
    let mut wheels = Vec::new();
    for (k, (x, z)) in [(-0.9f32, 1.4f32), (0.9, 1.4), (-0.9, -1.4), (0.9, -1.4)].into_iter().enumerate() {
        // (a cylinder on its side: its axis across the car)
        let mut v = Vec::new();
        let mut t = Vec::new();
        for s in 0..20u32 {
            let (a0, a1) = (s as f32 / 20. * std::f32::consts::TAU, (s + 1) as f32 / 20. * std::f32::consts::TAU);
            let b = v.len() as u32;
            for (a, side) in [(a0, -0.14f32), (a1, -0.14), (a1, 0.14), (a0, 0.14)] {
                v.push(CV { p: [side, 0.34 * a.cos(), 0.34 * a.sin()], n: [0., a.cos(), a.sin()], uv: [0.; 2] });
            }
            t.extend([b, b + 1, b + 2, b, b + 2, b + 3]);
        }
        add(v, t, 1, Some(k), &mut verts, &mut idx);
        wheels.push(Wheel { mid: [x, 0.34, z], front: z > 0., r: 0.34 });
    }
    let paint = Mat { name: String::new(), base: [0.4342, 0.0052, 0.0144, 1.], emissive: [0.; 3], metal: 0.6, rough: 0.25, clearcoat: 0., cc_rough: 0., normal: 1., spec: 1., tex: [None; 4], blend: false, double: false, paint: false, rear: false };
    let tyre = Mat { base: [0.0056, 0.0056, 0.0056, 1.], metal: 0., rough: 0.8, ..paint.clone() };
    let (len, wid, hgt) = (4.5, 2.08, 1.4);
    let lamps = vec![([wid / 2. - 0.28, hgt * 0.45, len / 2. - 0.1 + 0.08], true), ([-(wid / 2. - 0.28), hgt * 0.45, len / 2. - 0.1 + 0.08], true), ([wid / 2. - 0.28, hgt * 0.55, -len / 2. + 0.05 - 0.06], false), ([-(wid / 2. - 0.28), hgt * 0.55, -len / 2. + 0.05 - 0.06], false)];
    Model { name: "test".into(), verts, idx, parts, mats: vec![paint, tyre], texs: Vec::new(), wheels, lamps, len, wid, hgt }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pages_name_patterns() {
        assert!(find("Front Light L", FRONT) && find("frontlt", FRONT) && find("Lamp-F", FRONT) && find("HD_Light", FRONT));
        assert!(find("TailLight", REAR) && find("brake_light", REAR) && find("RedLight", REAR) && find("emissionRed", REAR));
        assert!(find("CarPaint_Red", PAINT) && find("coloured", PAINT) && find("colored", PAINT) && find("body_paint", PAINT));
        assert!(!find("Chassis", PAINT) && !find("Tyre", FRONT) && !find("rearview", REAR) && !find("M_DetailMetallic", REAR));
        assert!(find("interior_light", "int|interior") && find("wheel_FL", "wheel|tyre|tire|rim"));
    }

    #[test]
    fn meshoptimizers_vertex_codec_round_trip_of_a_known_buffer() {
        // (4 vertices of 4 bytes: every byte group all zeros after the deltas — the tail holds the first vertex)
        let mut buf = vec![0xa0u8];
        let (count, size) = (4usize, 4usize);
        let aligned = 16;
        for _ in 0..size {
            buf.extend(std::iter::repeat_n(0u8, (aligned / 16 + 3) / 4)); // (headers: 0 bits a group)
        }
        buf.extend([0u8; 28]); // (the tail: 32 bytes, the base vertex last)
        buf.extend([7, 8, 9, 10]);
        let mut out = vec![0u8; count * size];
        // (the decoder wants 24 bytes in hand before each group: here the tail gives them)
        decode_vertex(&mut out, count, size, &buf).unwrap();
        assert_eq!(out, [7, 8, 9, 10].repeat(4));
    }

    #[test]
    fn every_car_faces_forward() {
        // (its tail lights behind its middle, as it drives toward +z)
        for (file, len) in [("porsche-930.glb", 4.29f32), ("revuelto.glb", 4.95), ("hoonicorn.glb", 4.7), ("temerario.glb", 4.71), ("m4-csl.glb", 4.8)] {
            let m = model(file, super::super::car_file(file).unwrap(), len).unwrap();
            // (its tail lights by name; a model with none named, by its red see-through lens)
            let named = m.mats.iter().any(|x| x.rear);
            let red = |x: &Mat| if named { x.rear } else { x.base[0] > 0.5 && x.base[1] < 0.1 && x.base[2] < 0.1 && x.base[3] < 1. };
            let z: Vec<f32> = m.parts.iter().filter(|p| red(&m.mats[p.mat])).flat_map(|p| m.idx[p.first as usize..(p.first + p.count) as usize].iter().map(|&i| m.verts[i as usize].p[2])).collect();
            let at = z.iter().sum::<f32>() / z.len().max(1) as f32;
            eprintln!("{file}: tail lights at z {at:.2} ({} points, named {named})", z.len());
            assert!(!z.is_empty() && at < 0., "{file}: no tail lights found, or in front, at z {at}");
            // (and no wheel drawn as a tail light)
            assert!(m.parts.iter().all(|p| p.wheel.is_none() || !m.mats[p.mat].rear), "{file}: a wheel lit as a tail light");
        }
    }

    #[test]
    fn every_car_decodes_whole() {
        for (file, len) in [("porsche-930.glb", 4.29f32), ("m4-csl.glb", 4.8)] {
            let b = super::super::car_file(file).unwrap();
            let m = model(file, b, len).unwrap();
            assert!((m.len - len).abs() < 1e-3);
            assert!(m.wid > 1.5 && m.wid < 2.4 && m.hgt > 0.9 && m.hgt < 1.8, "{file}: {} × {}", m.wid, m.hgt);
            assert!(m.idx.len() > 30000 && m.idx.iter().all(|&i| (i as usize) < m.verts.len()));
            let (lo, hi) = m.verts.iter().fold((f32::INFINITY, f32::NEG_INFINITY), |(l, h), v| (l.min(v.p[2]), h.max(v.p[2])));
            assert!(lo > -len && hi < len, "{file}: from {lo} to {hi}");
            assert!(m.wheels.len() >= 4, "{file}: {} wheels", m.wheels.len());
            assert_eq!(m.lamps.len(), 4);
            // (paint found by its material's name, as the page's: the 930's are only numbered, so none — its twin as it is)
            assert_eq!(m.mats.iter().any(|x| x.paint), file == "m4-csl.glb", "{file}: its paint");
        }
    }
}
