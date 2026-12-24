// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// Orbit's ears (Space.ears): the old app's own. Its page heard them from the browser (earsFor, index.html): Chromium's
// HRTF — its PannerNode's, panningModel "HRTF" — a click from each of 72 directions round the head (0 in front, then
// right, behind and left), offline. Here they're carried, heard so by Electron's Chromium at each rate the engine may run
// at: ears.bin — u32 count, count u32 rates, then for each rate f32 [72][left, right][320], each direction's two ears
// from earsFor's one lead, as it took them. Made into the spectra earsFor handed over, line for line as it made them:
// the tail tapered, an FFT of 1024 (its fftInPlace), each band levelled by the average over every direction and both
// ears (over a third of an octave), each level raised to 1.4 with its timing kept and levelled again — in f32 wherever
// earsFor kept them in its Float32Array. Another rate takes the nearest set's.
use std::f64::consts::PI;
use std::sync::{Arc, Mutex};

const SET: &[u8] = include_bytes!("ears.bin");
const AZ: usize = 72; // (earsFor's EAR_AZ)
const SHARP: f64 = 1.4; // (its EAR_SHARP)
const LEN: usize = 320;
const M: usize = 1024; // (SPACE_N)

/// The rates the ears were heard at.
pub fn rates() -> Vec<f64> {
    (0..u(0)).map(|i| u(1 + i) as f64).collect()
}

fn u(i: usize) -> usize {
    u32::from_le_bytes(SET[4 * i..4 * i + 4].try_into().unwrap()) as usize
}

/// The ears for a rate — 72 directions, each [left re, left im, right re, right im] × 513 bands — made once a rate.
pub fn at(sr: f64) -> Arc<Vec<f32>> {
    let r = rates();
    let i = (0..r.len()).min_by(|&a, &b| (sr / r[a]).ln().abs().total_cmp(&(sr / r[b]).ln().abs())).unwrap();
    static MADE: Mutex<Vec<(usize, Arc<Vec<f32>>)>> = Mutex::new(Vec::new());
    let mut made = MADE.lock().unwrap();
    if let Some(e) = made.iter().find(|e| e.0 == i) {
        return e.1.clone();
    }
    let o = 4 * (1 + r.len()) + i * AZ * 2 * LEN * 4;
    let win: Vec<f64> = SET[o..o + AZ * 2 * LEN * 4].chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]) as f64).collect();
    let e = Arc::new(make(&win));
    made.push((i, e.clone()));
    e
}

// earsFor's own steps, from its clicks on
fn make(win: &[f64]) -> Vec<f32> {
    let b = M / 2 + 1;
    let (mut out, mut pw, mut re, mut im) = (vec![0f32; AZ * 4 * b], vec![0f64; b], vec![0f64; M], vec![0f64; M]);
    for a in 0..AZ {
        for e in 0..2 {
            re.fill(0.);
            im.fill(0.);
            for i in 0..LEN {
                re[i] = win[(a * 2 + e) * LEN + i] * if i < LEN - 64 { 1. } else { 0.5 + 0.5 * (PI * (i as f64 - LEN as f64 + 64.) / 64.).cos() }; // (its tail tapered)
            }
            fft_in_place(&mut re, &mut im);
            let o2 = a * 4 * b + e * 2 * b;
            for k in 0..b {
                out[o2 + k] = re[k] as f32;
                out[o2 + b + k] = im[k] as f32;
                pw[k] += (re[k] * re[k] + im[k] * im[k]) / (2 * AZ) as f64;
            }
        }
    }
    for k in 0..b {
        let lo = ((k as f64 / 1.12).floor() as usize).max(1);
        let hi = ((k as f64 * 1.12).ceil() as usize).min(b - 1).max(lo);
        let q: f64 = pw[lo..=hi].iter().sum();
        re[k] = 1. / (q / (hi - lo + 1) as f64 + 1e-12).sqrt(); // (the lowest band: its neighbour's)
    }
    let each = |f: &mut dyn FnMut(usize, usize)| (0..AZ).for_each(|a| (0..2).for_each(|e| (0..b).for_each(|k| f(a * 4 * b + e * 2 * b, k))));
    each(&mut |o2, k| {
        out[o2 + k] = (out[o2 + k] as f64 * re[k]) as f32;
        out[o2 + b + k] = (out[o2 + b + k] as f64 * re[k]) as f32;
    });
    // (each direction's difference from the average made a little more of — its level raised to SHARP, its timing kept —
    // and set level on average again)
    pw.fill(0.);
    each(&mut |o2, k| {
        let m = hypot(out[o2 + k] as f64, out[o2 + b + k] as f64) + 1e-12;
        let f = m.powf(SHARP - 1.);
        out[o2 + k] = (out[o2 + k] as f64 * f) as f32;
        out[o2 + b + k] = (out[o2 + b + k] as f64 * f) as f32;
        pw[k] += (m * f) * (m * f) / (2 * AZ) as f64;
    });
    each(&mut |o2, k| {
        let g = 1. / (pw[k] + 1e-12).sqrt();
        out[o2 + k] = (out[o2 + k] as f64 * g) as f32;
        out[o2 + b + k] = (out[o2 + b + k] as f64 * g) as f32;
    });
    out
}

// the page's fftInPlace: radix 2, in place, each step's turns as it worked them out (the same for every block of a step)
fn fft_in_place(re: &mut [f64], im: &mut [f64]) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let ang = -2. * PI / len as f64;
        let w: Vec<(f64, f64)> = (0..len / 2).map(|k| ((ang * k as f64).cos(), (ang * k as f64).sin())).collect();
        for i in (0..n).step_by(len) {
            for (k, &(c, sn)) in w.iter().enumerate() {
                let (a, b) = (i + k, i + k + len / 2);
                let (tr, ti) = (re[b] * c - im[b] * sn, re[b] * sn + im[b] * c);
                re[b] = re[a] - tr;
                im[b] = im[a] - ti;
                re[a] += tr;
                im[a] += ti;
            }
        }
        len <<= 1;
    }
}

// the page's Math.hypot (V8's): each over the larger, their squares summed with Kahan's carry
fn hypot(x: f64, y: f64) -> f64 {
    let max = x.abs().max(y.abs());
    if max == 0. {
        return 0.;
    }
    let (mut sum, mut c) = (0f64, 0f64);
    for v in [x.abs(), y.abs()] {
        let n = v / max;
        let s = n * n - c;
        let p = sum + s;
        c = (p - sum) - s;
        sum = p;
    }
    sum.sqrt() * max
}

#[cfg(test)]
mod tests {
    use super::*;
    // at every rate the set has (and between them, the nearest): 72 directions of both ears' spectra, every number a
    // number, each band as loud on average over every direction and both ears as earsFor left it (1)
    #[test]
    fn the_ears_load_at_each_rate() {
        let b = M / 2 + 1;
        for sr in rates() {
            let e = at(sr);
            assert_eq!(e.len(), AZ * 4 * b, "{sr}");
            assert!(e.iter().all(|v| v.is_finite()), "{sr}");
            for k in 0..b {
                let p = (0..2 * AZ).map(|ae| { let o = ae * 2 * b; (e[o + k] as f64).powi(2) + (e[o + b + k] as f64).powi(2) }).sum::<f64>() / (2 * AZ) as f64;
                assert!((p - 1.).abs() < 1e-5, "{sr} {k}: {p}");
            }
        }
        assert!(Arc::ptr_eq(&at(44_100.), &at(44_000.)) && Arc::ptr_eq(&at(48_000.), &at(50_000.)) && Arc::ptr_eq(&at(192_000.), &at(384_000.)));
        assert_eq!(rates(), [44_100., 48_000., 88_200., 96_000., 176_400., 192_000.]);
    }
}
