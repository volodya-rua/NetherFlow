// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
//! A moving AVIF (an image sequence) as a browser plays it, for the Pictures background: its frames' places and times
//! from its sample table (mp4parse, Mozilla's), their AV1 decoded here (rav1d: in Rust, without assembly — on Linux with
//! its own), each turned from YUV to RGB as the file says (its matrix and range, as H.273 numbers them — an HDR
//! one's light brought within the screen's), its alpha track's frames laid in as their clear parts; round and round as
//! its edit list says.

use super::{shown_for, Reel};
use mp4parse::{SampleEntry, Track, VideoCodecSpecific};
use rav1d::include::dav1d::data::Dav1dData;
use rav1d::include::dav1d::dav1d::{Dav1dContext, Dav1dSettings};
use rav1d::include::dav1d::picture::Dav1dPicture;
use rav1d::src::lib as dav1d;
use std::ptr::NonNull;
use std::sync::Arc;

/// Whether a file is a moving AVIF as a browser takes it: its major brand avis — or, neither avif nor avis, avis among its
/// others (libavif's rule: with avif's major brand, its still picture is shown even when it has frames).
pub(super) fn moves(b: &[u8]) -> bool {
    let n = b.get(..4).map_or(0, |n| u32::from_be_bytes([n[0], n[1], n[2], n[3]]) as usize);
    let major = b.get(8..12).filter(|_| b.get(4..8) == Some(b"ftyp"));
    major == Some(b"avis") || major.is_some_and(|m| m != b"avif") && b.get(16..n.min(b.len())).is_some_and(|c| c.chunks_exact(4).any(|x| x == b"avis"))
}

/// A moving AVIF's reel: how many frames it has, how many times it plays, its frames decoded one at a time as they're
/// asked for. None: not one, one more than `most` across, or one whose tables can't be read.
pub(super) fn reel(bytes: &Arc<[u8]>, most: u32) -> Option<Reel> {
    if !moves(bytes) {
        return None;
    }
    let cx = mp4parse::read_avif(&mut &bytes[..], mp4parse::ParseStrictness::Permissive).ok()?;
    let tracks = &cx.sequence.as_ref()?.tracks;
    let av1 = |t: &Track| t.stsd.as_ref()?.descriptions.iter().find_map(|e| match e {
        SampleEntry::Video(v) if matches!(v.codec_specific, VideoCodecSpecific::AV1Config(_)) => Some((v.width, v.height)),
        _ => None,
    });
    // (its colour: the first AV1 track that isn't another's alpha; its alpha: the one that says it's the colour's)
    let color = tracks.iter().find(|t| av1(t).is_some() && t.tref.as_ref().is_none_or(|r| r.references.is_empty()))?;
    let (w, h) = av1(color)?;
    if w.max(h) as u32 > most {
        return None;
    }
    let id = color.track_id?;
    let alpha = tracks.iter().find(|t| av1(t).is_some() && t.tref.as_ref().is_some_and(|r| r.has_auxl_reference(id)));
    let s = samples(color, bytes.len())?;
    let (n, plays) = (s.len(), plays(color.looped, color.tkhd.as_ref().map(|h| h.duration), color.edited_duration.map_or(0, |d| d.0)));
    let alpha = alpha.and_then(|t| Dec::new(samples(t, bytes.len())?, THREADS, most));
    let frames = Av1 { bytes: bytes.clone(), color: Dec::new(s, THREADS, most)?, alpha, prem: cx.premultiplied_alpha };
    Some(Reel { n, plays, frames: Box::new(frames) })
}

/// A track's samples as its tables say (stsc, stco, stsz, stts): each one's place in the file, its length, and how long
/// it's shown (s). None: a table missing or not adding up, a sample past the file's end or empty, or more samples than
/// half the file's bytes (each holds a frame's header at least: a crafted table can't ask for more).
fn samples(t: &Track, len: usize) -> Option<Vec<(usize, usize, f64)>> {
    let (stsc, stco, stsz, stts) = (t.stsc.as_ref()?, t.stco.as_ref()?, t.stsz.as_ref()?, t.stts.as_ref()?);
    let scale = t.timescale?.0.max(1) as f64;
    let (mut out, mut sizes) = (Vec::new(), stsz.sample_sizes.iter());
    for (k, run) in stsc.samples.iter().enumerate() {
        let end = stsc.samples.get(k + 1).map_or(stco.offsets.len() as u64 + 1, |r| r.first_chunk as u64);
        for chunk in run.first_chunk as u64..end {
            let mut at = *stco.offsets.get((chunk as usize).checked_sub(1)?)?;
            for _ in 0..run.samples_per_chunk {
                let n = if stsz.sample_size > 0 { stsz.sample_size } else { *sizes.next()? } as u64;
                if n == 0 || at.checked_add(n)? > len as u64 || out.len() >= len / 2 {
                    return None;
                }
                out.push((at as usize, n as usize, 0.));
                at += n;
            }
        }
    }
    let mut times = stts.samples.iter().flat_map(|s| std::iter::repeat_n(s.sample_delta, s.sample_count as usize));
    for s in &mut out {
        s.2 = times.next().unwrap_or(0) as f64 / scale;
    }
    (!out.is_empty()).then_some(out)
}

/// How many times it plays (0: for ever), as a browser reads its edit list (libavif's way): one that repeats fills the
/// track's whole time, `total`, one edit's length (`one`) at a time, rounded up — all ones, or more times than can be
/// counted, for ever; one that doesn't repeat, once; none, for ever.
fn plays(looped: Option<bool>, total: Option<u64>, one: u64) -> u32 {
    match (looped, total) {
        (Some(false), _) => 1,
        (Some(true), Some(t)) if t != u64::MAX && t != u32::MAX as u64 && one > 0 => u32::try_from(t.div_ceil(one)).map_or(0, |n| n.max(1)),
        _ => 0,
    }
}

/// A moving AVIF's frames, decoded in order as they're asked for: its colour track's and its alpha track's (if any) by
/// decoders of their own.
struct Av1 {
    bytes: Arc<[u8]>,
    color: Dec,
    alpha: Option<Dec>,
    prem: bool, // (its colour premultiplied by its alpha: the file says so)
}

impl Iterator for Av1 {
    type Item = (image::RgbaImage, f64);
    fn next(&mut self) -> Option<Self::Item> {
        let (f, secs) = self.color.next(&self.bytes)?;
        let a = self.alpha.as_mut().and_then(|d| d.next(&self.bytes));
        Some((rgba(&f, a.as_ref().map(|a| &a.0), self.prem)?, shown_for(secs * 1000.)))
    }
}

/// rav1d's AV1 decoder for one track's samples, in order: a frame out for each (an AVIF's samples hold one shown frame
/// each), on threads of its own (`threads`: the count, and the frames decoded at once — without assembly one frame at a
/// time is too slow for 1080p at 24 a second). The frames made for the screen stay one ahead at most (play()): the ones
/// decoding here wait as AV1 until they're asked for.
struct Dec {
    c: Option<Dav1dContext>,
    s: Vec<(usize, usize, f64)>,
    fed: usize,     // (the samples given it)
    out: usize,     // (the frames it's given)
    in_: Dav1dData, // (a sample given it that it hasn't taken yet)
}

// ponytail: a fixed count — 4 threads, 3 frames at once, as measured best for 1080p at 24 a second
// (more were no faster) — sized by the computer's cores if slower ones fall behind
const THREADS: (i32, i32) = (4, 3);

// (dav1d's "not yet", −EAGAIN: 11 on Windows and Linux)
const EAGAIN: i32 = -11;

impl Dec {
    fn new(s: Vec<(usize, usize, f64)>, (threads, at_once): (i32, i32), most: u32) -> Option<Dec> {
        let mut d = Dec { c: None, s, fed: 0, out: 0, in_: Dav1dData::default() };
        let mut set = std::mem::MaybeUninit::<Dav1dSettings>::uninit();
        unsafe {
            dav1d::dav1d_default_settings(NonNull::new(set.as_mut_ptr())?);
            let mut set = set.assume_init();
            // (one picture out a sample, its highest layer; never a frame more than `most` square)
            (set.n_threads, set.max_frame_delay, set.all_layers, set.frame_size_limit) = (threads, at_once, 0, most * most);
            if dav1d::dav1d_open(Some(NonNull::from(&mut d.c)), Some(NonNull::from(&mut set))).0 != 0 {
                return None;
            }
        }
        d.c.is_some().then_some(d)
    }

    /// Its next frame, and how long its sample says it's shown: samples given it until one comes out (the first only once
    /// it's decoding as many as it decodes at once), the last ones drained. None: no more, or one couldn't be decoded.
    fn next(&mut self, b: &[u8]) -> Option<(Frame, f64)> {
        let c = self.c?;
        let mut f = Frame(Dav1dPicture::default());
        let mut idle = 0; // (asked with none to give: the second time, what it's decoding comes out)
        loop {
            unsafe {
                if self.in_.sz == 0 && self.fed < self.s.len() {
                    let (at, len, _) = self.s[self.fed];
                    let p = dav1d::dav1d_data_create(Some(NonNull::from(&mut self.in_)), len);
                    if p.is_null() {
                        return None;
                    }
                    std::ptr::copy_nonoverlapping(b[at..at + len].as_ptr(), p, len);
                    self.fed += 1;
                }
                if self.in_.sz == 0 {
                    idle += 1;
                } else if !matches!(dav1d::dav1d_send_data(Some(c), Some(NonNull::from(&mut self.in_))).0, 0 | EAGAIN) {
                    return None; // (taken, or not yet — a frame to give first —, or a broken one)
                }
                match dav1d::dav1d_get_picture(Some(c), Some(NonNull::from(&mut f.0))).0 {
                    0 => break,
                    EAGAIN if idle < 2 => {}
                    _ => return None,
                }
            }
        }
        self.out += 1;
        Some((f, self.s.get(self.out - 1)?.2))
    }
}

impl Drop for Dec {
    fn drop(&mut self) {
        unsafe {
            dav1d::dav1d_data_unref(Some(NonNull::from(&mut self.in_)));
            dav1d::dav1d_close(Some(NonNull::from(&mut self.c)));
        }
    }
}

/// A decoded frame, let go when dropped.
struct Frame(Dav1dPicture);

impl Drop for Frame {
    fn drop(&mut self) {
        unsafe { dav1d::dav1d_picture_unref(Some(NonNull::from(&mut self.0))) };
    }
}

/// A frame as RGBA, straight colours: its YUV turned to RGB as its sequence header says (its primaries, transfer, matrix
/// and range: colours()), at 8 bits; its alpha from `alpha`'s luma (as its own range says), or opaque; a premultiplied
/// one's colour divided back out.
fn rgba(f: &Frame, alpha: Option<&Frame>, prem: bool) -> Option<image::RgbaImage> {
    let p = &f.0;
    let (w, h, bits) = (usize::try_from(p.p.w).ok()?, usize::try_from(p.p.h).ok()?, p.p.bpc as u32);
    let seq = unsafe { p.seq_hdr?.as_ref() };
    let px = colours(seq.pri, seq.trc, seq.mtrx, seq.color_range != 0, bits);
    let mut out = vec![0u8; w * h * 4];
    match bits {
        8 => yuv::<u8, _>(p, w, h, &px, &mut out)?,
        10 | 12 => yuv::<u16, _>(p, w, h, &px, &mut out)?,
        _ => return None,
    }
    if let Some(a) = alpha.map(|a| &a.0).filter(|a| (a.p.w, a.p.h) == (p.p.w, p.p.h)) {
        let full = unsafe { a.seq_hdr?.as_ref() }.color_range != 0;
        match a.p.bpc {
            8 => alpha_in::<u8>(a, w, h, full, &mut out)?,
            10 | 12 => alpha_in::<u16>(a, w, h, full, &mut out)?,
            _ => {}
        }
    }
    if prem {
        for px in out.chunks_exact_mut(4).filter(|px| px[3] > 0 && px[3] < 255) {
            let a = px[3] as u16;
            for c in &mut px[..3] {
                *c = ((*c as u16 * 255 + a / 2) / a).min(255) as u8;
            }
        }
    }
    image::RgbaImage::from_raw(w as u32, h as u32, out)
}

/// A frame's plane k (0: luma; 1, 2: chroma) as samples, `pw` × `rows`, and its rows' stride in samples. None: none, or
/// its stride odd for its samples.
fn plane<T>(p: &Dav1dPicture, k: usize, pw: usize, rows: usize) -> Option<(&[T], usize)> {
    let (st, sz) = (p.stride[k.min(1)], std::mem::size_of::<T>() as isize);
    if st <= 0 || st % sz != 0 || rows == 0 {
        return None;
    }
    let st = (st / sz) as usize;
    Some((unsafe { std::slice::from_raw_parts(p.data[k]?.as_ptr() as *const T, st * (rows - 1) + pw) }, st))
}

/// A frame's YUV turned to RGBA by `px` (colours()), its chroma (half across, or across and down — or none, grey)
/// spread over the pixels it covers bilinearly, each nearer chroma sample weighed 3 to the farther's 1 (sited between
/// the pixels, as JPEG's and most encoders'); in bands of rows, a thread each (a 1080p frame in a few ms).
fn yuv<T: Copy + Into<i32> + Sync, F: Fn([i32; 3]) -> [u8; 3] + Sync>(p: &Dav1dPicture, w: usize, h: usize, px: &F, out: &mut [u8]) -> Option<()> {
    let (sx, sy) = match p.p.layout {
        1 => (1, 1),
        2 => (1, 0),
        _ => (0, 0),
    };
    let (cw, ch) = ((w + sx) >> sx, (h + sy) >> sy);
    let (y, ys) = plane::<T>(p, 0, w, h)?;
    let uv = if p.p.layout == 0 { None } else { Some((plane::<T>(p, 1, cw, ch)?, plane::<T>(p, 2, cw, ch)?)) };
    let (grey, i) = (1i32 << (p.p.bpc - 1), |s: T| -> i32 { s.into() });
    let band = h.div_ceil(THREADS.0 as usize);
    std::thread::scope(|sc| {
        for (b, out) in out.chunks_mut(band * w * 4).enumerate() {
            sc.spawn(move || {
                let (mut tu, mut tv) = (vec![4 * grey; cw], vec![4 * grey; cw]);
                for (row, o) in (b * band..).zip(out.chunks_exact_mut(w * 4)) {
                    // (the chroma rows over this one, 3 : 1 toward the nearer: 4 times the sample)
                    if let Some(((u, cs), (v, _))) = uv {
                        let c0 = row >> sy;
                        let c1 = if sy == 0 { c0 } else if row & 1 == 0 { c0.saturating_sub(1) } else { (c0 + 1).min(ch - 1) };
                        for x in 0..cw {
                            tu[x] = 3 * i(u[c0 * cs + x]) + i(u[c1 * cs + x]);
                            tv[x] = 3 * i(v[c0 * cs + x]) + i(v[c1 * cs + x]);
                        }
                    }
                    for (x, (yy, o)) in y[row * ys..][..w].iter().zip(o.chunks_exact_mut(4)).enumerate() {
                        let c0 = x >> sx;
                        let c1 = if sx == 0 { c0 } else if x & 1 == 0 { c0.saturating_sub(1) } else { (c0 + 1).min(cw - 1) };
                        let (y, u, v) = (i(*yy), (3 * tu[c0] + tu[c1] + 8) >> 4, (3 * tv[c0] + tv[c1] + 8) >> 4);
                        o[..3].copy_from_slice(&px([y, u, v]));
                        o[3] = 255;
                    }
                }
            });
        }
    });
    Some(())
}

/// An alpha frame's luma laid in as the frame's alpha, 8 bits, as its range says.
fn alpha_in<T: Copy + Into<i32>>(a: &Dav1dPicture, w: usize, h: usize, full: bool, out: &mut [u8]) -> Option<()> {
    let (y, ys) = plane::<T>(a, 0, w, h)?;
    let m = yuv_m(0, 1, full, a.p.bpc as u32)[1]; // (GBR's G: the luma alone, at its range)
    for row in 0..h {
        for (yy, o) in y[row * ys..][..w].iter().zip(out[row * w * 4..][..w * 4].chunks_exact_mut(4)) {
            o[3] = ((m[0] * Into::<i32>::into(*yy) + m[3]) >> 16).clamp(0, 255) as u8;
        }
    }
    Some(())
}

/// The matrix that turns a frame's samples (Y, U, V, 1) to R′, G′ and B′ (0…1): its matrix coefficients and range as the
/// file says, at its bit depth — numbered as H.273 numbers them: 0 (GBR), 8 (YCgCo), the Kr/Kb ones, and the
/// chroma-derived one (12) by its primaries' (`pri`) own; unspecified (2) — and one not written here — as BT.601, as
/// browsers take an unspecified one. Constant luminance (10, 13) and ICtCp (14), not a sum: to Y′, Cb and Cr (Wide's).
fn yuv_f(mc: u32, pri: u32, full: bool, bits: u32) -> [[f64; 4]; 3] {
    let k = (1u32 << (bits.max(8) - 8)) as f64;
    let (max, mid) = (((1u32 << bits.max(8)) - 1) as f64, 128. * k);
    // (a sample to its share: Y' = (Y − yo)·ys, U' = (U − mid)·cs, V' too)
    let (yo, ys, cs) = if full { (0., 1. / max, 1. / max) } else { (16. * k, 1. / (219. * k), 1. / (224. * k)) };
    // (R, G and B from Y', U', V' and 1)
    let rows: [[f64; 4]; 3] = match mc {
        0 => [[0., 0., ys / cs, (mid - yo) * ys], [1., 0., 0., 0.], [0., ys / cs, 0., (mid - yo) * ys]], // (GBR: G in Y, B in U, R in V, each at Y's range)
        8 => [[1., -1., 1., 0.], [1., 1., 0., 0.], [1., -1., -1., 0.]],
        10 | 13 | 14 => [[1., 0., 0., 0.], [0., 1., 0., 0.], [0., 0., 1., 0.]],
        _ => {
            let (kr, kb) = match mc {
                1 => (0.2126, 0.0722),
                4 => (0.30, 0.11),
                7 => (0.212, 0.087),
                9 => (0.2627, 0.0593),
                12 => npm(pri).map_or((0.2126, 0.0722), |m| (m[1][0], m[1][2])),
                _ => (0.299, 0.114),
            };
            let kg = 1. - kr - kb;
            [[1., 0., 2. * (1. - kr), 0.], [1., -2. * kb * (1. - kb) / kg, -2. * kr * (1. - kr) / kg, 0.], [1., 2. * (1. - kb), 0., 0.]]
        }
    };
    rows.map(|[a, b, c, d]| [a * ys, b * cs, c * cs, d - a * ys * yo - (b + c) * cs * mid])
}

/// yuv_f's matrix to 8-bit R, G and B, times 65536 and rounded.
fn yuv_m(mc: u32, pri: u32, full: bool, bits: u32) -> [[i32; 4]; 3] {
    let f = |x: f64| (x * 255. * 65536.).round() as i32;
    yuv_f(mc, pri, full, bits).map(|[a, b, c, d]| [f(a), f(b), f(c), f(d) + 32768])
}

/// A frame's samples (Y, U, V) to 8-bit R, G and B as the file says them (H.273's numbers): by a sum (yuv_m), or — HDR,
/// constant luminance, ICtCp — by Wide. Unspecified primaries: BT.2020's for HDR, else BT.709's; an unspecified matrix:
/// HDR's, BT.2020's (an SDR one's as yuv_f says).
fn colours(pri: u32, trc: u32, mc: u32, full: bool, bits: u32) -> impl Fn([i32; 3]) -> [u8; 3] + Sync {
    let hdr = matches!(trc, 16 | 18);
    let pri = if npm(pri).is_some() { pri } else if hdr { 9 } else { 1 };
    let mc = if mc == 2 && hdr { 9 } else { mc };
    let (m, wide) = (yuv_m(mc, pri, full, bits), Wide::new(pri, trc, mc, full, bits));
    move |s| match &wide {
        Some(x) => x.px(s),
        None => m.map(|r| ((r[0] * s[0] + r[1] * s[1] + r[2] * s[2] + r[3]) >> 16).clamp(0, 255) as u8),
    }
}

/// What turns a frame's samples to the screen's colours where a sum alone can't. HDR (PQ, HLG): its light, white at
/// 203 cd/m² (BT.2408's HDR white: the screen's white, as players take it), in BT.709's
/// primaries, brought within the screen's range by the Möbius curve players use (mobius(): the brightest of R, G and B
/// bent past 0.3 to reach white at 1000 cd/m², the three kept in step), sRGB — HLG's light through BT.2100's OOTF (its
/// luminance to the power 0.2). Constant luminance (10, 13) and ICtCp (14) turned back as H.273 says. Its transfer read
/// from tables: a 1080p frame is two million pixels.
// ponytail: the peak taken as 1000 cd/m² for every HDR file (what players take for one that doesn't say) — a file's
// MaxCLL moves only its highlights, a few % with this curve
struct Wide {
    m: [[f32; 4]; 3],          // (samples to R′G′B′ — or Y′, Cb, Cr: yuv_f)
    mc: u32,                   // (its matrix: H.273's number)
    k: [f32; 3],               // (Kr, Kg, Kb)
    n: [f32; 4],               // (constant luminance: Cb's scale below 0 and above, Cr's)
    ict: [[f32; 3]; 3],        // (ICtCp to L′M′S′)
    lms: [[f32; 3]; 3],        // (LMS to RGB)
    lin: Vec<f32>,             // (a signal, 0…1 in 4096 steps, to its light: the file's transfer turned back)
    out: Vec<u8>,              // (light, 0…1 in 16384 steps, to 8 bits: sRGB's — SDR, the file's own transfer)
    hdr: Option<(Vec<f32>, [f32; 3], [[f32; 3]; 3])>, // (HDR: HLG's OOTF, its gain by its light's luminance, 0…1 in 16384
    // steps — none for PQ; that luminance's sums; its RGB to BT.709's)
}

// (BT.2100's ICtCp from L′M′S′, × 4096: PQ's, and HLG's — taken too for an SDR transfer, which H.273 leaves unsaid:
// HLG's range is its; and its LMS from BT.2020's RGB)
const ICT_PQ: [[f64; 3]; 3] = [[2048., 2048., 0.], [6610., -13613., 7003.], [17933., -17390., -543.]];
const ICT_HLG: [[f64; 3]; 3] = [[2048., 2048., 0.], [3625., -7465., 3840.], [9500., -9212., -288.]];
const LMS: [[f64; 3]; 3] = [[1688., 2146., 262.], [683., 2951., 462.], [99., 309., 3688.]];

impl Wide {
    /// None: SDR with a matrix a sum turns (yuv_m's). `pri`: known (colours()).
    fn new(pri: u32, trc: u32, mc: u32, full: bool, bits: u32) -> Option<Wide> {
        let hdr = matches!(trc, 16 | 18);
        if !hdr && !matches!(mc, 10 | 13 | 14) {
            return None;
        }
        let f = |m: [[f64; 3]; 3]| m.map(|r| r.map(|x| x as f32));
        let (y, to709) = (npm(pri)?[1], mm(inv(npm(1)?), npm(pri)?));
        let (kr, kb) = if mc == 10 { (0.2627, 0.0593) } else { (y[0], y[2]) };
        let e = |x: f64| 2. * tf(trc, x, false) as f32;
        let ict = if trc == 16 { ICT_PQ } else { ICT_HLG };
        Some(Wide {
            m: yuv_f(mc, pri, full, bits).map(|r| r.map(|x| x as f32)),
            mc,
            k: [kr, 1. - kr - kb, kb].map(|x| x as f32),
            n: [e(1. - kb), 2. - e(kb), e(1. - kr), 2. - e(kr)],
            ict: f(inv(ict.map(|r| r.map(|x| x / 4096.)))),
            lms: f(inv(LMS.map(|r| r.map(|x| x / 4096.)))),
            lin: (0..=4096).map(|i| tf(trc, i as f64 / 4096., true) as f32).collect(),
            out: (0..=1 << 14).map(|i| (tf(if hdr { 13 } else { trc }, i as f64 / 16384., false) * 255.).round() as u8).collect(),
            hdr: hdr.then(|| {
                let ootf = if trc == 18 { (0..=1 << 14).map(|i| PEAK * (i as f32 / 16384.).powf(0.2)).collect() } else { vec![] };
                (ootf, y.map(|x| x as f32), f(to709))
            }),
        })
    }

    fn px(&self, s: [i32; 3]) -> [u8; 3] {
        let [a, b, c] = self.m.map(|r| r[0] * s[0] as f32 + r[1] * s[1] as f32 + r[2] * s[2] as f32 + r[3]);
        let lin = |x: f32| self.lin[(x.clamp(0., 1.) * 4096. + 0.5) as usize];
        let [r, g, b] = match self.mc {
            // (constant luminance: B′ and R′ from Y′, each side of 0 by its own scale; G from the light they leave)
            10 | 13 => {
                let (bl, rl, y) = (lin(a + b * self.n[(b > 0.) as usize]), lin(a + c * self.n[2 + (c > 0.) as usize]), lin(a));
                [rl, (y - self.k[0] * rl - self.k[2] * bl) / self.k[1], bl]
            }
            14 => mv(self.lms, mv(self.ict, [a, b, c]).map(lin)),
            _ => [lin(a), lin(b), lin(c)],
        };
        let v = match &self.hdr {
            None => [r, g, b],
            Some((ootf, ys, to709)) => {
                // (its light, white 1 — 203 cd/m²: PQ's 1 is 10000 cd/m²; HLG's scene light shown on a 1000 cd/m² screen)
                let k = if ootf.is_empty() { 10000. / 203. } else { ootf[((ys[0] * r + ys[1] * g + ys[2] * b).clamp(0., 1.) * 16384. + 0.5) as usize] };
                let v = mv(*to709, [r * k, g * k, b * k]);
                let top = v[0].max(v[1]).max(v[2]).max(1e-6);
                let t = mobius(top) / top;
                v.map(|x| x * t)
            }
        };
        v.map(|x| self.out[(x.clamp(0., 1.) * 16384. + 0.5) as usize])
    }
}

// (1000 cd/m², white 1)
const PEAK: f32 = 1000. / 203.;

/// The Möbius tone curve (its j 0.3) for light up to PEAK: itself to 0.3, then bent to reach 1 at PEAK.
fn mobius(x: f32) -> f32 {
    const J: f32 = 0.3;
    if x <= J {
        return x;
    }
    let (a, b) = (-J * J * (PEAK - 1.) / (J * J - 2. * J + PEAK), (J * J - 2. * J * PEAK + PEAK) / (PEAK - 1.));
    (b * b + 2. * b * J + J * J) / (b - a) * (x + a) / (x + b)
}

/// H.273's transfer `trc` (its Table 3: a signal, 0…1, from its light, 0…1 — PQ's 1 being 10000 cd/m², HLG's its scene's
/// peak) — or, `back`, the light from a signal. One not written here: BT.709's (BT.601's and BT.2020's are the same).
fn tf(trc: u32, x: f64, back: bool) -> f64 {
    let x = x.clamp(0., 1.);
    let (m1, m2, c1, c2, c3) = (2610. / 16384., 2523. / 32., 3424. / 4096., 2413. / 128., 2392. / 128.); // (PQ's)
    let (a, b, c) = (0.17883277, 0.28466892, 0.55991073); // (HLG's)
    let (al, be) = (1.09929682680944, 0.018053968510807); // (BT.709's)
    match (trc, back) {
        (16, false) => ((c1 + c2 * x.powf(m1)) / (1. + c3 * x.powf(m1))).powf(m2),
        (16, true) => ((x.powf(1. / m2) - c1).max(0.) / (c2 - c3 * x.powf(1. / m2))).powf(1. / m1),
        (18, false) if x <= 1. / 12. => (3. * x).sqrt(),
        (18, false) => a * (12. * x - b).ln() + c,
        (18, true) if x <= 0.5 => x * x / 3.,
        (18, true) => (((x - c) / a).exp() + b) / 12.,
        (13, false) if x <= 0.0031308 => 12.92 * x,
        (13, false) => 1.055 * x.powf(1. / 2.4) - 0.055,
        (13, true) if x <= 0.04045 => x / 12.92,
        (13, true) => ((x + 0.055) / 1.055).powf(2.4),
        (8, _) => x,
        (4 | 5, _) => x.powf(if trc == 4 { 2.2f64 } else { 2.8 }.powf(if back { 1. } else { -1. })),
        (_, false) if x < be => 4.5 * x,
        (_, false) => al * x.powf(0.45) - (al - 1.),
        (_, true) if x < 4.5 * be => x / 4.5,
        (_, true) => ((x + al - 1.) / al).powf(1. / 0.45),
    }
}

/// H.273's colour primaries `pri` (its Table 2: R, G, B and white, x and y each) as the matrix from their linear RGB to
/// XYZ — its middle row each one's share of the light (Kr, Kg, Kb). None: unspecified, or one not written here.
fn npm(pri: u32) -> Option<[[f64; 3]; 3]> {
    let (d65, c) = ([0.3127, 0.3290], [0.310, 0.316]);
    let p: [[f64; 2]; 4] = match pri {
        1 => [[0.64, 0.33], [0.30, 0.60], [0.15, 0.06], d65],
        4 => [[0.67, 0.33], [0.21, 0.71], [0.14, 0.08], c],
        5 => [[0.64, 0.33], [0.29, 0.60], [0.15, 0.06], d65],
        6 | 7 => [[0.630, 0.340], [0.310, 0.595], [0.155, 0.070], d65],
        8 => [[0.681, 0.319], [0.243, 0.692], [0.145, 0.049], c],
        9 => [[0.708, 0.292], [0.170, 0.797], [0.131, 0.046], d65],
        11 => [[0.680, 0.320], [0.265, 0.690], [0.150, 0.060], [0.314, 0.351]],
        12 => [[0.680, 0.320], [0.265, 0.690], [0.150, 0.060], d65],
        22 => [[0.630, 0.340], [0.295, 0.605], [0.155, 0.077], d65],
        _ => return None,
    };
    let xyz = p.map(|[x, y]| [x / y, 1., (1. - x - y) / y]);
    let m: [[f64; 3]; 3] = std::array::from_fn(|i| [xyz[0][i], xyz[1][i], xyz[2][i]]);
    let s = mv(inv(m), xyz[3]); // (each primary's light, so the three make the white)
    Some(m.map(|r| [r[0] * s[0], r[1] * s[1], r[2] * s[2]]))
}

fn inv(m: [[f64; 3]; 3]) -> [[f64; 3]; 3] {
    let c = |r: usize, k: usize| m[(r + 1) % 3][(k + 1) % 3] * m[(r + 2) % 3][(k + 2) % 3] - m[(r + 1) % 3][(k + 2) % 3] * m[(r + 2) % 3][(k + 1) % 3];
    let det = m[0][0] * c(0, 0) + m[0][1] * c(0, 1) + m[0][2] * c(0, 2);
    std::array::from_fn(|i| std::array::from_fn(|j| c(j, i) / det))
}

fn mm(a: [[f64; 3]; 3], b: [[f64; 3]; 3]) -> [[f64; 3]; 3] {
    std::array::from_fn(|i| std::array::from_fn(|j| a[i][0] * b[0][j] + a[i][1] * b[1][j] + a[i][2] * b[2][j]))
}

fn mv<T: Copy + std::ops::Mul<Output = T> + std::ops::Add<Output = T>>(m: [[T; 3]; 3], v: [T; 3]) -> [T; 3] {
    m.map(|r| r[0] * v[0] + r[1] * v[1] + r[2] * v[2])
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::MOST_SIDE;

    // Samples to RGB as browsers turn them: BT.601's and BT.709's reds at limited range, white and black at each range
    // and depth, GBR and YCgCo
    #[test]
    fn yuv_turns_to_rgb_as_the_file_says() {
        let px = |mc: u32, full: bool, bits: u32, yuv: [i32; 3]| colours(2, 2, mc, full, bits)(yuv).map(i32::from);
        let near = |a: [i32; 3], b: [i32; 3]| a.iter().zip(b).all(|(a, b)| (a - b).abs() <= 1);
        assert_eq!(px(2, false, 8, [235, 128, 128]), [255; 3], "unspecified: BT.601");
        assert_eq!(px(6, false, 8, [16, 128, 128]), [0; 3]);
        assert!(near(px(6, false, 8, [81, 90, 240]), [255, 0, 0]), "{:?}", px(6, false, 8, [81, 90, 240]));
        assert!(near(px(1, false, 8, [63, 102, 240]), [255, 0, 0]), "{:?}", px(1, false, 8, [63, 102, 240]));
        assert!(near(px(5, true, 8, [76, 85, 255]), [255, 0, 0]), "full range: JPEG's red");
        assert_eq!(px(9, false, 10, [940, 512, 512]), [255; 3], "10 bits");
        assert_eq!(px(9, true, 12, [4095, 2048, 2048]), [255; 3], "12 bits");
        assert_eq!(px(0, true, 8, [10, 20, 30]), [30, 10, 20], "GBR");
        assert_eq!(px(8, true, 8, [100, 128 + 20, 128 - 30]), [50, 120, 110], "YCgCo");
        assert!(near(px(12, false, 8, [63, 102, 240]), [255, 0, 0]), "chroma-derived, primaries unspecified: BT.709's");
    }

    // HDR tone-mapped and the matrices a sum can't do, as the test clips' patches (64 x 40, eight flat patches, AV1
    // lossless, made from known colours by a converter — or to the specs' letter where it reads them its own way): each
    // patch's samples, and the colours it must show. HDR: the converter's own (to light, white 203 cd/m², BT.709's
    // primaries, the Möbius curve at 1000 cd/m², sRGB) — 20, 100, 203 and 1000 cd/m² greys, a red, green and blue,
    // BT.2020's green; HLG through BT.2100's OOTF (the converter takes it a colour at a time: saturated ones up to 35
    // apart, 67 in ICtCp). SDR: the colours it was made from (constant luminance as H.273 says: the converter goes through BT.1886, up
    // to 27 apart; ICtCp with an SDR transfer, which H.273 leaves unsaid: HLG's sums)
    #[test]
    fn hdr_is_tone_mapped_and_each_matrix_read_as_it_is() {
        const HDR: [[u8; 3]; 8] = [[88, 88, 88], [180, 180, 180], [215, 215, 215], [255, 255, 255], [242, 0, 45], [0, 219, 57], [0, 67, 240], [0, 207, 0]];
        const SDR: [[u8; 3]; 8] = [[200, 40, 40], [40, 180, 60], [40, 60, 200], [220, 200, 60], [60, 200, 210], [190, 60, 190], [128, 128, 128], [240, 240, 240]];
        #[rustfmt::skip]
        let cases: [(&str, [u32; 4], [[i32; 3]; 8], [[u8; 3]; 8]); 8] = [
            ("PQ", [9, 16, 9, 10], [[377, 512, 512], [509, 512, 512], [573, 512, 512], [723, 512, 512], [459, 467, 616], [519, 452, 435], [413, 633, 487], [390, 335, 286]], HDR),
            ("HLG", [9, 18, 9, 10], [[361, 512, 512], [616, 512, 512], [721, 512, 512], [940, 512, 512], [490, 422, 731], [614, 381, 345], [413, 762, 461], [487, 282, 218]], HDR),
            ("ICtCp, PQ", [9, 16, 14, 10], [[377, 512, 512], [509, 512, 512], [573, 512, 512], [723, 512, 512], [511, 463, 777], [536, 283, 428], [464, 723, 361], [502, 150, 412]], HDR),
            ("ICtCp, HLG", [9, 18, 14, 10], [[361, 512, 512], [616, 512, 512], [721, 512, 512], [940, 512, 512], [617, 441, 811], [659, 234, 424], [534, 722, 321], [599, 102, 395]], HDR),
            ("chroma-derived, P3's primaries", [12, 1, 12, 8], [[82, 111, 198], [135, 91, 72], [73, 192, 113], [182, 64, 143], [161, 148, 66], [102, 171, 179], [126, 128, 128], [222, 128, 128]], SDR),
            ("chroma-derived constant luminance", [1, 1, 13, 8], [[100, 101, 209], [148, 85, 72], [81, 200, 110], [186, 65, 146], [171, 145, 68], [113, 172, 189], [126, 128, 128], [222, 128, 128]], SDR),
            ("BT.2020's constant luminance", [9, 14, 10, 10], [[434, 389, 839], [580, 348, 286], [311, 797, 447], [752, 258, 582], [667, 589, 276], [472, 671, 764], [504, 512, 512], [888, 512, 512]], SDR),
            ("ICtCp, an SDR transfer", [9, 1, 14, 10], [[443, 518, 874], [560, 183, 356], [333, 813, 367], [745, 189, 617], [656, 500, 292], [495, 825, 704], [504, 512, 512], [888, 512, 512]], SDR),
        ];
        for (name, [pri, trc, mc, bits], yuv, want) in cases {
            let got = yuv.map(colours(pri, trc, mc, false, bits));
            assert!(got.iter().zip(want).all(|(g, w)| g.iter().zip(w).all(|(g, w)| g.abs_diff(w) <= 1)), "{name}: {got:?}");
        }
        assert_ne!(colours(12, 1, 12, false, 8)([82, 111, 198]), colours(12, 1, 2, false, 8)([82, 111, 198]), "12 isn't BT.601");
        assert_eq!(colours(2, 16, 2, false, 10)([459, 467, 616]), colours(9, 16, 9, false, 10)([459, 467, 616]), "HDR, unspecified: BT.2020's");
    }

    // tests/pic-hdr.avif (the PQ clip above as a file, its two frames the same): its colours as its header says them
    #[test]
    fn an_hdr_avif_is_tone_mapped() {
        let b: Arc<[u8]> = include_bytes!("../../../tests/pic-hdr.avif")[..].into();
        let im = reel(&b, MOST_SIDE).expect("read").frames.next().expect("a frame").0;
        for (k, want) in [[88, 88, 88], [180, 180, 180], [215, 215, 215], [255, 255, 255], [242, 0, 45], [0, 219, 57], [0, 67, 240], [0, 207, 0]].into_iter().enumerate() {
            let p = im.get_pixel(8 + 16 * (k as u32 % 4), 10 + 20 * (k as u32 / 4));
            assert!(p.0[..3].iter().zip(want).all(|(a, b): (&u8, u8)| a.abs_diff(b) <= 1), "{k}: {p:?}");
        }
    }

    // An edit list as libavif reads it (the ones FFmpeg writes: -loop 0 and -loop 2)
    #[test]
    fn an_edit_list_says_how_many_times() {
        assert_eq!(plays(Some(true), Some(0x7fff_ffff_ffff_ffff), 3000), 0, "for ever");
        assert_eq!(plays(Some(true), Some(4000), 2000), 2);
        assert_eq!(plays(Some(true), Some(4001), 2000), 3, "rounded up");
        assert_eq!(plays(Some(true), Some(u32::MAX as u64), 2000), 0, "all ones");
        assert_eq!((plays(Some(false), Some(4000), 2000), plays(None, Some(4000), 2000)), (1, 0), "no repeat: once; none: for ever");
    }

    // tests/pic-moving.avif (32 x 24, made by FFmpeg with libaom: red, green, blue, the right half clear; shown 1/10 s,
    // 1/4 s, 1/20 s; played 3 times): read as a browser plays it; a still one, or not one, isn't
    #[test]
    fn an_animated_avif_moves_as_a_browser_plays_it() {
        let b: Arc<[u8]> = include_bytes!("../../../tests/pic-moving.avif")[..].into();
        assert!(moves(&b) && !moves(include_bytes!("../../../tests/pic.avif")) && !moves(b"not a picture"));
        let rl = reel(&b, MOST_SIDE).expect("read");
        assert_eq!((rl.n, rl.plays), (3, 3));
        let frames: Vec<_> = rl.frames.collect();
        assert!(frames.len() == 3 && frames.iter().map(|f| f.1).zip([0.1, 0.25, 0.05]).all(|(a, b)| (a - b).abs() < 1e-9), "{:?}", frames.iter().map(|f| f.1).collect::<Vec<_>>());
        let near = |p: &image::Rgba<u8>, c: [u8; 4]| p.0.iter().zip(c).all(|(a, b)| a.abs_diff(b) < 24);
        for (k, c) in [[255, 0, 0, 255], [0, 200, 0, 255], [0, 0, 255, 255]].into_iter().enumerate() {
            let im = &frames[k].0;
            assert_eq!(im.dimensions(), (32, 24));
            assert!(near(im.get_pixel(4, 12), c) && im.get_pixel(28, 12)[3] < 8, "{k}: {:?} {:?}", im.get_pixel(4, 12), im.get_pixel(28, 12));
        }
        assert!(reel(&include_bytes!("../../../tests/pic.avif")[..].into(), MOST_SIDE).is_none());
    }

    // decoded by rav1d's own assembly (Linux's build) or by its plain Rust (the others'), the very same picture: every
    // frame of a moving 1080p one as one number, that must be the same in every build
    #[test]
    fn every_frame_is_the_same_in_every_build() {
        let b: Arc<[u8]> = include_bytes!("../../../tests/pic-moving-1080.avif")[..].into();
        let (mut n, mut sum) = (0, 0u64);
        for (im, _) in reel(&b, MOST_SIDE).expect("read").frames {
            n += 1;
            sum = im.as_raw().chunks_exact(8).fold(sum, |s, px| (s ^ u64::from_le_bytes(px.try_into().unwrap())).wrapping_mul(0x100_0000_01b3).rotate_left(5));
        }
        assert_eq!((n, sum), (48, 11608479158356114255));
    }

    // made: its first frame, its others to come; kept in the profile as it is, to move, and listed there
    #[test]
    fn a_moving_avif_is_made_and_kept_as_it_is() {
        use super::super::{keep, listed, make, Fit};
        let dir = std::env::temp_dir().join(format!("netherflow-avif-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let at = dir.join("a.avif");
        std::fs::write(&at, include_bytes!("../../../tests/pic-moving.avif")).unwrap();
        let (pic, _, moves) = make(&at, Fit { w: 1280, h: 800, sigma: 0., b: 0. }, None, 1, (0, 0)).unwrap();
        assert!(moves.is_some_and(|m| m.n == 3 && m.plays == 3) && (pic.w, pic.h) == (32, 40));
        let (kept, bad, failed) = keep(vec![at], Some(dir.join("kept")));
        assert!(!failed && bad == 0 && kept[0].ends_with("000001.avif") && listed(&dir.join("kept")) == kept, "{kept:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
