// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// A story's video on Android, as mf.rs makes it with Windows' Media Foundation: the song's seconds decoded by the sound
// engine itself, the clip written with the phone's own H.264 and AAC encoders into an MP4 (StoryVideo.kt), and its
// pictures read back (the tests' checks).
use crate::android::story as ask;
use std::path::Path;
use std::sync::Mutex;

pub struct On; // (nothing to start: Android's codecs are always there)

impl On {
    pub fn start() -> Result<On, String> {
        Ok(On)
    }
}

pub fn sound(url: &str, from: f64, secs: f64, got: &dyn Fn(f32), stop: &dyn Fn() -> bool) -> Result<(u32, Vec<[f32; 2]>), String> {
    netherflow_sound::piece(url, from, secs, got, stop).map(|p| (48000, p))
}

// (one at a time: a stopped one may still be letting go)
static ONE: Mutex<()> = Mutex::new(());

// (an even w × h picture, blue first, as the encoders take it: BT.709 video levels, a colour for each 2 × 2)
fn i420(px: &[u8], w: usize, h: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(w * h * 3 / 2);
    out.extend(px.chunks_exact(4).map(|p| {
        let (b, g, r) = (p[0] as i32, p[1] as i32, p[2] as i32);
        (((47 * r + 157 * g + 16 * b + 128) >> 8) + 16) as u8
    }));
    let (cw, ch) = (w / 2, h / 2);
    let (mut us, mut vs) = (Vec::with_capacity(cw * ch), Vec::with_capacity(cw * ch));
    for y in 0..ch {
        for x in 0..cw {
            let mut s = [0i32; 3];
            for i in [0, 1, w, w + 1] {
                let p = (y * 2 * w + x * 2 + i) * 4;
                (0..3).for_each(|c| s[c] += px[p + c] as i32);
            }
            let [b, g, r] = s; // (four times over)
            us.push((((-26 * r - 86 * g + 112 * b + 512) >> 10) + 128) as u8);
            vs.push((((112 * r - 102 * g - 10 * b + 512) >> 10) + 128) as u8);
        }
    }
    out.extend(us);
    out.extend(vs);
    out
}

#[allow(clippy::too_many_arguments)]
pub fn encode(path: &Path, w: u32, h: u32, fps: u32, bits: u32, n: usize, frame: &mut dyn FnMut(usize) -> Option<Vec<u8>>, rate: u32, pcm: &[[f32; 2]]) -> Result<(), String> {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    // (what Android answers: nothing if it's done, else why not)
    let told = |op, b: &[u8], at: i64| ask(op, b, at)?.map_or(Ok(()), |e| Err(String::from_utf8_lossy(&e).into_owned()));
    let us = |i: usize, per: u32| (i as u64 * 1_000_000 / per as u64) as i64;
    let mut put = || -> Result<(), String> {
        told(0, format!("{}\n{w}\n{h}\n{fps}\n{bits}\n{rate}", path.display()).as_bytes(), 0)?;
        let mut heard = 0;
        for i in 0..n {
            told(1, &i420(&frame(i).ok_or("cancelled")?, w as usize, h as usize), us(i, fps))?;
            // (the sound up to this picture's end, beside it)
            let to = ((i + 1) * rate as usize / fps as usize).min(pcm.len());
            if to > heard {
                let b: Vec<u8> = pcm[heard..to].iter().flat_map(|f| f.iter().flat_map(|s| ((s.clamp(-1., 1.) * 32767.).round() as i16).to_le_bytes())).collect();
                told(2, &b, us(heard, rate))?;
                heard = to;
            }
        }
        told(3, &[], 0)
    };
    let r = put();
    if r.is_err() {
        let _ = told(4, &[], 0);
    }
    r
}

#[allow(clippy::type_complexity)]
pub fn frames(path: &Path, at: &[f64]) -> Result<(u32, u32, f64, f64, Vec<Vec<u8>>), String> {
    let mut out = (0, 0, 0., 0., Vec::new());
    for t in at {
        let mut v = ask(5, path.to_string_lossy().as_bytes(), (t * 1e6) as i64)?.ok_or("couldn't be read back")?;
        if v.len() < 16 + 4 || v.len() % 4 != 0 {
            return Err(String::from_utf8_lossy(&v).into_owned());
        }
        let n = |i: usize| u32::from_be_bytes([v[i], v[i + 1], v[i + 2], v[i + 3]]);
        let (w, h, ms, count) = (n(0), n(4), n(8), n(12));
        (out.0, out.1, out.2, out.3) = (w, h, ms as f64 / 1000., count as f64 * 1000. / ms.max(1) as f64);
        v.drain(..16);
        v.chunks_exact_mut(4).for_each(|p| p.swap(0, 2));
        out.4.push(v);
    }
    Ok(out)
}
