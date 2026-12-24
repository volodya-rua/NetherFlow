// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// A part of a song listened through ahead of a Smooth mix ("scan"): where its sound starts and truly ends, whether it
// fades out and from when, its tempo and where a beat falls, and how loud its body is. Read by a decoder of its own
// (mono, low rate: a few hundred milliseconds of work for a minute), never the players'.
use serde_json::{json, Value};
use std::time::{Duration, Instant};

pub const R: u32 = 22050;
const WIN: usize = R as usize / 20; // (50 ms: the level's step)
const HOP: usize = R as usize / 100; // (~10 ms: the beat's step)
const HT: f64 = HOP as f64 / R as f64; // (in seconds)

/// {"op":"scan","k":…,"w":"out"|"in","url":…,"from":s,"len":s}: the song's part from `from` for `len` seconds (to its end, if that comes first).
pub fn run(url: &str, from: f64, len: f64, tail: bool) -> Result<Value, String> {
    #[cfg(windows)]
    unsafe {
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
    }
    let mut s = crate::mf::Source::open(url, R)?;
    if from > 0. {
        s.seek(from);
    }
    let (max, t0, mut x, mut eof) = ((len * R as f64) as usize, Instant::now(), Vec::<f32>::new(), false);
    while x.len() < max && t0.elapsed() < Duration::from_secs(25) {
        match s.read()? {
            Some(fr) => x.extend(fr.iter().map(|f| (f[0] + f[1]) * 0.5)),
            None => {
                eof = true;
                break;
            }
        }
    }
    x.truncate(max);
    let mut v = analyze(&x, from, tail)?;
    v["eof"] = json!(eof);
    Ok(v)
}

/// The numbers for samples `x` (mono, R) that start `from` seconds into the song: lead (first sound), end (last sound), fade
/// (from when it's going down for good), per (the beat's period, s; 0: none found), beat (one beat's time: the last in the
/// part if `tail`, else the first), conf (0..1: how steady that beat is), rms (the body's level), last (the level of its final second).
pub fn analyze(x: &[f32], from: f64, tail: bool) -> Result<Value, String> {
    let rms: Vec<f32> = x.chunks(WIN).map(|c| (c.iter().map(|v| v * v).sum::<f32>() / c.len() as f32).sqrt()).collect();
    if rms.len() < 20 {
        return Err("too little to listen to".into());
    }
    let mut sorted = rms.clone();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let body = sorted[sorted.len() * 9 / 10];
    let at = |i: usize| from + i as f64 * 0.05;
    if body < 0.003 {
        return Ok(json!({ "ev": "scan", "silent": true, "from": from, "d": at(rms.len()), "rms": body }));
    }
    let sm = |k: usize| -> Vec<f32> { (0..rms.len()).map(|i| { let (a, b) = (i.saturating_sub(k), (i + k + 1).min(rms.len())); rms[a..b].iter().sum::<f32>() / (b - a) as f32 }).collect() };
    let (s1, s5) = (sm(1), sm(5));
    let thr = (body * 0.02).max(0.0015);
    let lead = s1.iter().position(|&v| v > thr).unwrap_or(0);
    let end = s1.iter().rposition(|&v| v > thr).map_or(rms.len(), |i| i + 1);
    let fade = s5.iter().rposition(|&v| v >= body * 0.5).map_or(0, |i| i + 1).min(end);
    let last = rms[end.saturating_sub(20)..end].iter().sum::<f32>() / 20f32.min(end as f32);
    // the beat: the low and the whole sound's rises, each hop (10 ms), against their own recent level
    let (mut y1, mut y2, a) = (0f32, 0f32, 0.05f32);
    let eps = (body * 0.01).powi(2);
    let (mut lo, mut fu) = (Vec::new(), Vec::new());
    for c in x.chunks(HOP) {
        let (mut l, mut f) = (0f32, 0f32);
        for &v in c {
            y1 += a * (v - y1);
            y2 += a * (y1 - y2);
            l += y2 * y2;
            f += v * v;
        }
        lo.push((l / c.len() as f32 + eps).ln());
        fu.push((f / c.len() as f32 + eps).ln());
    }
    let odf: Vec<f32> = (1..lo.len()).map(|j| (lo[j] - lo[j - 1]).clamp(0., 3.) + 0.5 * (fu[j] - fu[j - 1]).clamp(0., 3.)).collect();
    let n = odf.len();
    let mut z = vec![0f32; n];
    let mut run = 0f32;
    for j in 0..n {
        run += odf[j] - if j >= 100 { odf[j - 100] } else { 0. };
        z[j] = odf[j] - run / j.min(100).max(1) as f32; // (minus its recent mean)
    }
    let r = |l: usize| -> f32 { if l >= n { 0. } else { (0..n - l).map(|j| z[j] * z[j + l]).sum::<f32>() / (n - l) as f32 } };
    let r0 = r(0).max(1e-9);
    let (mut best, mut top) = (0usize, 0f32);
    if n > 400 {
        for l in 33..=100 {
            let sc = (r(l) + 0.5 * r(2 * l)) * if l > 80 { 0.9 } else { 1. }; // (a tempo between 75 and 150 preferred to its half)
            if sc > top {
                (best, top) = (l, sc);
            }
        }
    }
    let (mut per, mut beat, conf) = (0f64, 0f64, (top / (1.5 * r0)).clamp(0., 1.) as f64);
    if best > 0 {
        // (the period and phase together: where, across the part, the rises fall at every period — the period tried a tenth
        // of a hop apart, so a beat found at the part's end isn't a few hundredths off)
        let g = |l: f64, p: usize| -> f32 { (0..(n as f64 / l) as usize).map(|i| z[((p as f64 + i as f64 * l).round() as usize).min(n - 1)]).sum() };
        let (mut l, mut p0, mut top) = (best as f64, 0f64, f32::MIN);
        for step in -10..=10 {
            let lt = best as f64 + step as f64 * 0.1;
            for p in 0..lt.round() as usize {
                let sc = g(lt, p);
                if sc > top {
                    (l, p0, top) = (lt, p as f64, sc);
                }
            }
        }
        per = l * HT;
        let idx = if tail { (((end * 5).min(n) as f64 - 1. - p0) / l).floor() } else { 0. }; // (the last before the sound's end)
        beat = from + (p0 + idx * l + 1.) * HT; // (the odf's step is of the hop before: +1 hop)
    }
    Ok(json!({ "ev": "scan", "from": from, "d": at(rms.len()), "lead": at(lead), "end": at(end), "fade": at(fade), "per": per, "beat": beat, "conf": conf, "rms": body, "last": last }))
}

#[cfg(test)]
mod tests {
    use super::*;

    // 60 s at 120 beats a minute (a 60 Hz thump each half second, a first hit at 1.3 s: a lead-in of silence), fading out from 40 s and silent from 52
    fn song() -> Vec<f32> {
        (0..60 * R as usize)
            .map(|i| {
                let t = i as f64 / R as f64;
                let b = (t - 1.3).rem_euclid(0.5);
                let g = if t < 1.3 || t > 52. { 0. } else if t > 40. { 1. - (t - 40.) / 12. } else { 1. };
                (g * ((2. * std::f64::consts::PI * 60. * b).sin() * (-b * 9.).exp() * 0.5 + (2. * std::f64::consts::PI * 220. * t).sin() * 0.1)) as f32
            })
            .collect()
    }

    #[test]
    fn finds_the_sound_the_fade_and_the_beat() {
        let v = analyze(&song(), 100., true).unwrap();
        let f = |k: &str| v[k].as_f64().unwrap();
        assert!((f("lead") - 101.3).abs() < 0.15, "{v}");
        assert!((f("end") - 152.).abs() < 1.0, "{v}");
        assert!((38. + 100. ..46. + 100.).contains(&f("fade")), "{v}");
        assert!((f("per") - 0.5).abs() < 0.01 && f("conf") > 0.3, "{v}");
        let off = (f("beat") - 101.3).rem_euclid(0.5);
        assert!(off < 0.03 || off > 0.47, "{v}");
        assert_eq!(analyze(&vec![0.0; 44100], 0., true).unwrap()["silent"], true);
    }
}
