// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// The six sound tools (Crossfeed, Clarity, Loudness at low volume, Night mode, Singer close, Feel the bass) heard through
// the engine's own graph, offline: what each does to real songs, by the numbers, and clips to listen to. The songs:
// NF_SONGS (a folder of 48 kHz stereo WAVs); the clips: NF_CLIPS.
//   NF_SONGS=… NF_CLIPS=… cargo test --release -- --ignored --nocapture tools_on_real_songs
use super::*;
use crate::fx::Fft;

pub const SR: f64 = 48000.;

pub fn read_wav(p: &str) -> Vec<[f32; 2]> {
    let b = std::fs::read(p).unwrap_or_default();
    let (mut i, mut bits, mut ch, mut float) = (12, 16, 2, false);
    while i + 8 <= b.len() {
        let len = u32::from_le_bytes([b[i + 4], b[i + 5], b[i + 6], b[i + 7]]) as usize;
        let body = &b[i + 8..(i + 8 + len).min(b.len())];
        match &b[i..i + 4] {
            b"fmt " => {
                float = u16::from_le_bytes([body[0], body[1]]) == 3;
                ch = u16::from_le_bytes([body[2], body[3]]) as usize;
                bits = u16::from_le_bytes([body[14], body[15]]) as usize;
            }
            b"data" => {
                let w = bits / 8;
                return body
                    .chunks_exact(w * ch)
                    .map(|f| {
                        let s = |k: usize| {
                            let c = &f[k.min(ch - 1) * w..][..w];
                            if float { f32::from_le_bytes([c[0], c[1], c[2], c[3]]) } else { i16::from_le_bytes([c[0], c[1]]) as f32 / 32768. }
                        };
                        [s(0), s(1)]
                    })
                    .collect();
            }
            _ => {}
        }
        i += 8 + len + (len & 1);
    }
    Vec::new()
}

pub fn write_wav(p: &str, s: &[[f32; 2]]) {
    let n = (s.len() * 4) as u32;
    let mut b = Vec::with_capacity(n as usize + 44);
    for part in [&b"RIFF"[..], &(36 + n).to_le_bytes(), b"WAVEfmt ", &16u32.to_le_bytes(), &1u16.to_le_bytes(), &2u16.to_le_bytes(), &48000u32.to_le_bytes(), &192000u32.to_le_bytes(), &4u16.to_le_bytes(), &16u16.to_le_bytes(), b"data", &n.to_le_bytes()] {
        b.extend_from_slice(part);
    }
    for f in s {
        for c in f {
            b.extend_from_slice(&((c.clamp(-1., 1.) * 32767.).round() as i16).to_le_bytes());
        }
    }
    std::fs::write(p, b).unwrap();
}

pub fn write_wav32(p: &str, s: &[[f32; 2]]) {
    let n = (s.len() * 8) as u32;
    let mut b = Vec::with_capacity(n as usize + 44);
    for part in [&b"RIFF"[..], &(36 + n).to_le_bytes(), b"WAVEfmt ", &16u32.to_le_bytes(), &3u16.to_le_bytes(), &2u16.to_le_bytes(), &48000u32.to_le_bytes(), &384000u32.to_le_bytes(), &8u16.to_le_bytes(), &32u16.to_le_bytes(), b"data", &n.to_le_bytes()] {
        b.extend_from_slice(part);
    }
    for f in s {
        for c in f {
            b.extend_from_slice(&c.to_le_bytes());
        }
    }
    std::fs::write(p, b).unwrap();
}

/// What the app says to the engine of its tools, these changed from all off.
pub fn fx(over: Value) -> Value {
    let mut v = json!({ "op": "fx", "sing": 0, "space": "Off", "cross": "Off", "clarity": false, "lowvol": -1, "night": false });
    for (k, x) in over.as_object().into_iter().flatten() {
        v[k] = x.clone();
    }
    v
}

/// What a controller would feel (Feel the bass), in the song's own time: how fast its big and small motors turn each
/// ms, and where each kick it's given was found (s) — as the engine's tick has it, the output 20 ms late (a usual
/// Windows output), each push sent once it's decided and 40 ms before its kick's heard, whichever's later.
#[derive(Default)]
pub struct Felt {
    pub big: Vec<f32>,
    pub small: Vec<f32>,
    pub ev: Vec<f64>,
}

pub fn felt(hits: &[crate::feel::Hit], how: u32, ms: usize) -> Felt {
    let (lat, tick) = (0.02, 0.002);
    let mut plan = crate::feel::Plan::default();
    let mut f = Felt::default();
    let mut k = 0;
    for i in 0..ms {
        let t = i as f64 / 1000.;
        while k < hits.len() {
            let h = &hits[k];
            let start = (h.dec as f64 / SR + tick - 0.01 - lat).max(h.at as f64 / SR - crate::feel::LEAD);
            if start > t {
                break;
            }
            if (how == 1) == h.light {
                plan.add(start, h);
                if !h.fin {
                    f.ev.push(h.at as f64 / SR);
                }
            }
            k += 1;
        }
        let (b, s) = plan.at(t, how);
        f.big.push(b);
        f.small.push(s);
    }
    f
}

/// The graph playing `song` on player 0 at volume `vol`, each command said at its second: `secs` of what's heard, and
/// what a controller would feel (Feel the bass as it was last set).
pub fn render(song: &[[f32; 2]], vol: f64, cmds: &[(f64, Value)], secs: f64) -> (Vec<[f32; 2]>, Felt) {
    let sh = Arc::new(Shared::new());
    sh.rate.store(48000, Relaxed);
    let dec: Vec<mpsc::Sender<Cmd>> = (0..PLAYERS).map(|_| mpsc::channel().0).collect();
    let (tx, _ev) = mpsc::channel();
    let (keys, ai) = (mpsc::channel().0, mpsc::channel().0);
    let say = |v: &Value| {
        command(v, &sh, &dec, &tx, &keys, &ai);
    };
    say(&json!({ "op": "vol", "id": 0, "v": vol }));
    say(&json!({ "op": "src", "id": 0, "url": "song", "at": 0 }));
    say(&json!({ "op": "play", "id": 0 }));
    sh.p[0].buf.lock().unwrap().extend(song.iter().copied());
    let mut g = graph(sh.clone(), 48000, 2);
    let n = (secs * SR) as usize;
    let (mut out, mut hits) = (Vec::with_capacity(n + 480), Vec::new());
    let mut buf = vec![0f32; 960];
    let mut k = 0;
    while out.len() < n {
        let t = out.len() as f64 / SR;
        while k < cmds.len() && cmds[k].0 <= t + 1e-9 {
            let mut c = cmds[k].1.clone();
            if c["op"] == "fx" && c["level"].is_null() {
                c["level"] = json!(vol.min(1.)); // (the volume, as the app tells it with the tools)
            }
            say(&c);
            k += 1;
        }
        g(&mut buf);
        out.extend(buf.chunks(2).map(|c| [c[0], c[1]]));
        hits.extend(sh.kicks.lock().unwrap().drain(..));
    }
    out.truncate(n);
    let how = sh.bass.load(Relaxed);
    (out, felt(&hits, how.max(1), (secs * 1000.) as usize))
}

// ---- measures ----

#[derive(Clone, Copy, Default)]
struct Bi {
    b: [f64; 3],
    a: [f64; 2],
    z: [f64; 2],
}
impl Bi {
    fn run(&mut self, x: f64) -> f64 {
        let y = self.b[0] * x + self.z[0];
        self.z[0] = self.b[1] * x - self.a[0] * y + self.z[1];
        self.z[1] = self.b[2] * x - self.a[1] * y;
        y
    }
}

/// BS.1770's K-weighting at 48 kHz, each ear.
fn kw(x: &[[f32; 2]]) -> Vec<[f64; 2]> {
    let shelf = Bi { b: [1.53512485958697, -2.69169618940638, 1.19839281085285], a: [-1.69065929318241, 0.73248077421585], z: [0.; 2] };
    let hp = Bi { b: [1., -2., 1.], a: [-1.99004745483398, 0.99007225036621], z: [0.; 2] };
    let mut f = [[shelf, hp], [shelf, hp]];
    x.iter()
        .map(|s| {
            [0, 1].map(|c| {
                let y = f[c][0].run(s[c] as f64);
                f[c][1].run(y)
            })
        })
        .collect()
}

/// Each 400 ms block's loudness (LUFS), every 100 ms.
pub fn blocks(x: &[[f32; 2]]) -> Vec<f64> {
    let k = kw(x);
    let (w, hop) = (19200, 4800);
    (0..k.len().saturating_sub(w) / hop + 1).map(|i| -0.691 + 10. * (k[i * hop..i * hop + w].iter().map(|s| s[0] * s[0] + s[1] * s[1]).sum::<f64>() / w as f64 + 1e-20).log10()).collect()
}

/// Integrated loudness (LUFS), gated as BS.1770 gates it.
pub fn lufs(x: &[[f32; 2]]) -> f64 {
    let b: Vec<f64> = blocks(x).into_iter().filter(|&l| l > -70.).collect();
    let mean = |v: &[f64]| -0.691 + 10. * (v.iter().map(|l| 10f64.powf((l + 0.691) / 10.)).sum::<f64>() / v.len().max(1) as f64).log10();
    let rel = mean(&b) - 10.;
    mean(&b.iter().copied().filter(|&l| l > rel).collect::<Vec<_>>())
}

/// A percentile of a list.
pub fn pct(v: &[f64], p: f64) -> f64 {
    let mut s = v.to_vec();
    s.sort_by(f64::total_cmp);
    s[((s.len() - 1) as f64 * p).round() as usize]
}

/// The spectrum (power each ear, and their cross term), averaged over 8192-point Hann frames.
pub struct Spec {
    pub ll: Vec<f64>,
    pub rr: Vec<f64>,
    pub lr: Vec<f64>,
}
pub fn spec(x: &[[f32; 2]]) -> Spec {
    const N: usize = 8192;
    let fft = Fft::new(N);
    let win: Vec<f64> = (0..N).map(|i| 0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / N as f64).cos()).collect();
    let mut s = Spec { ll: vec![0.; N / 2], rr: vec![0.; N / 2], lr: vec![0.; N / 2] };
    let mut at = 0;
    while at + N <= x.len() {
        let (mut re, mut im) = (vec![0.; N], vec![0.; N]);
        for i in 0..N {
            re[i] = x[at + i][0] as f64 * win[i];
            im[i] = x[at + i][1] as f64 * win[i];
        }
        fft.run(&mut re, &mut im, false);
        for k in 0..N / 2 {
            let j = (N - k) % N;
            let (lr, li, rr, ri) = ((re[k] + re[j]) / 2., (im[k] - im[j]) / 2., (im[k] + im[j]) / 2., (re[j] - re[k]) / 2.);
            s.ll[k] += lr * lr + li * li;
            s.rr[k] += rr * rr + ri * ri;
            s.lr[k] += lr * rr + li * ri;
        }
        at += N / 2;
    }
    s
}
impl Spec {
    fn sum(&self, lo: f64, hi: f64, f: impl Fn(usize) -> f64) -> f64 {
        (0..self.ll.len()).filter(|&k| (lo..hi).contains(&(k as f64 * SR / 8192.))).map(f).sum::<f64>()
    }
    /// Both ears' power in a band, dB.
    pub fn db(&self, lo: f64, hi: f64) -> f64 {
        10. * (self.sum(lo, hi, |k| self.ll[k] + self.rr[k]) + 1e-30).log10()
    }
    /// How alike the two ears are in a band (1 the same, 0 unrelated, -1 opposite).
    pub fn corr(&self, lo: f64, hi: f64) -> f64 {
        self.sum(lo, hi, |k| self.lr[k]) / (self.sum(lo, hi, |k| self.ll[k]) * self.sum(lo, hi, |k| self.rr[k])).sqrt().max(1e-30)
    }
    /// The middle's power over the sides', dB, in a band.
    pub fn mid_side(&self, lo: f64, hi: f64) -> f64 {
        let m = self.sum(lo, hi, |k| self.ll[k] + self.rr[k] + 2. * self.lr[k]);
        let s = self.sum(lo, hi, |k| self.ll[k] + self.rr[k] - 2. * self.lr[k]);
        10. * (m.max(1e-30) / s.max(1e-30)).log10()
    }
    /// The sides' power (left less right), dB, in a band.
    pub fn side_db(&self, lo: f64, hi: f64) -> f64 {
        10. * self.sum(lo, hi, |k| self.ll[k] + self.rr[k] - 2. * self.lr[k]).max(1e-30).log10()
    }
    /// The left's power over the right's, dB, in a band.
    pub fn lr_db(&self, lo: f64, hi: f64) -> f64 {
        10. * (self.sum(lo, hi, |k| self.ll[k]).max(1e-30) / self.sum(lo, hi, |k| self.rr[k]).max(1e-30)).log10()
    }
}

pub const BANDS: [(f64, f64); 8] = [(20., 80.), (80., 250.), (250., 800.), (800., 2500.), (2500., 5000.), (5000., 10000.), (10000., 16000.), (16000., 21000.)];

/// The kicks in a song, as they're heard: where its lows' level (zero-phase, so on time) rises fastest, well over its
/// level around — seconds.
pub fn beats(x: &[[f32; 2]]) -> Vec<f64> {
    let mut lp = [Bi::default(); 2];
    let w = std::f64::consts::TAU * 120. / SR;
    let (s, c) = w.sin_cos();
    let al = s / (2. * std::f64::consts::FRAC_1_SQRT_2);
    for b in &mut lp {
        *b = Bi { b: [(1. - c) / 2. / (1. + al), (1. - c) / (1. + al), (1. - c) / 2. / (1. + al)], a: [-2. * c / (1. + al), (1. - al) / (1. + al)], z: [0.; 2] };
    }
    let mono: Vec<f64> = x.iter().map(|s| (s[0] + s[1]) as f64 * 0.5).collect();
    let mut y: Vec<f64> = mono.iter().map(|&v| lp[0].run(v)).collect();
    y.reverse();
    let mut y: Vec<f64> = y.into_iter().map(|v| lp[1].run(v)).collect();
    y.reverse();
    // (its level, 4 ms, both ways)
    let a = 1. - (-1. / (0.004 * SR)).exp();
    let mut e: Vec<f64> = y.iter().map(|v| v * v).collect();
    for pass in 0..2 {
        let mut m = 0.;
        let it: Box<dyn Iterator<Item = usize>> = if pass == 0 { Box::new(0..e.len()) } else { Box::new((0..e.len()).rev()) };
        for i in it {
            m += (e[i] - m) * a;
            e[i] = m;
        }
    }
    let d = 240; // (5 ms)
    let rise: Vec<f64> = (0..e.len()).map(|i| if i >= d { (e[i] - e[i - d]).max(0.) } else { 0. }).collect();
    // (a kick: its rise the most within 150 ms either side, and over a third of the loudest rises around it)
    let top = pct(&rise.iter().copied().filter(|&r| r > 0.).collect::<Vec<_>>(), 0.995);
    let span = (0.15 * SR) as usize;
    let mut out = Vec::new();
    let mut i = span;
    while i + span < rise.len() {
        if rise[i] > top * 0.25 && rise[i - span..i + span].iter().all(|&r| r <= rise[i]) {
            // (on time: where the level crosses half way up its rise)
            let (lo, hi) = (e[i.saturating_sub(d * 4)], e[(i + d * 2).min(e.len() - 1)]);
            let mid = lo + (hi - lo) * 0.5;
            let j = (i.saturating_sub(d * 4)..i + d * 2).find(|&j| e[j] >= mid).unwrap_or(i);
            out.push(j as f64 / SR);
            i += span;
        } else {
            i += 1;
        }
    }
    out
}

/// The most of a sound's energy above 4 kHz in any 5 ms, dB under full scale (a click: broadband, so it shows there
/// over a song made of low notes alone), between two seconds.
pub fn hf_burst(x: &[[f32; 2]], from: f64, to: f64) -> f64 {
    let w = std::f64::consts::TAU * 4000. / SR;
    let (s, c) = w.sin_cos();
    let al = s / (2. * std::f64::consts::FRAC_1_SQRT_2);
    let one = Bi { b: [(1. + c) / 2. / (1. + al), -(1. + c) / (1. + al), (1. + c) / 2. / (1. + al)], a: [-2. * c / (1. + al), (1. - al) / (1. + al)], z: [0.; 2] };
    let mut hp = [[one; 4]; 2];
    let mut most = 0f64;
    let (mut e, a) = (0f64, 1. - (-1. / (0.005 * SR)).exp());
    for (i, f) in x.iter().enumerate() {
        let mut y = [f[0] as f64, f[1] as f64];
        for c in 0..2 {
            for b in &mut hp[c] {
                y[c] = b.run(y[c]);
            }
        }
        e += (y[0] * y[0] + y[1] * y[1] - e) * a;
        let t = i as f64 / SR;
        if t >= from && t < to {
            most = most.max(e);
        }
    }
    10. * (most + 1e-30).log10()
}

/// How late `y` is against `x`, in frames (0 … most): where their middles are most alike.
pub fn lag(x: &[[f32; 2]], y: &[[f32; 2]], most: usize) -> usize {
    let at = x.len() / 2;
    let m = |v: &[[f32; 2]], i: usize| (v[i][0] + v[i][1]) as f64;
    let c = |d: usize| (0..48000).map(|i| m(x, at + i) * m(y, at + i + d)).sum::<f64>();
    (0..most).map(|d| (d, c(d))).max_by(|a, b| a.1.total_cmp(&b.1)).map_or(0, |b| b.0)
}

/// The gain (dB) from `x` to `y` (`d` frames late) over each 10 ms.
pub fn gains(x: &[[f32; 2]], y: &[[f32; 2]], d: usize) -> Vec<f64> {
    let p = |v: &[[f32; 2]]| v.iter().map(|s| (s[0] * s[0] + s[1] * s[1]) as f64).sum::<f64>();
    (0..(x.len().min(y.len().saturating_sub(d))) / 480).map(|k| 10. * (p(&y[k * 480 + d..k * 480 + d + 480]).max(1e-20) / p(&x[k * 480..k * 480 + 480]).max(1e-20)).log10()).collect()
}

/// Pumping: how far the gain swings within each second (its 95th percentile less its 5th), the median second's — dB.
pub fn pumping(g: &[f64]) -> f64 {
    let w: Vec<f64> = g.chunks(100).filter(|c| c.len() == 100).map(|c| pct(c, 0.95) - pct(c, 0.05)).collect();
    if w.is_empty() { 0. } else { pct(&w, 0.5) }
}

/// The song as a dynamic one: 4 s parts at these levels (dB), eased between over 0.2 s.
pub fn dynamic(song: &[[f32; 2]], levels: &[f64]) -> Vec<[f32; 2]> {
    let part = 4. * SR;
    song.iter()
        .enumerate()
        .map(|(i, s)| {
            let k = i as f64 / part;
            let (a, b) = (levels[(k as usize).min(levels.len() - 1)], levels[(k as usize + 1).min(levels.len() - 1)]);
            let e = ((k.fract() * part - (part - 0.2 * SR)) / (0.2 * SR)).clamp(0., 1.);
            let g = 10f64.powf((a + (b - a) * e) / 20.) as f32;
            [s[0] * g, s[1] * g]
        })
        .collect()
}

/// The two low notes a click is listened for over (a different blend in each ear).
pub fn low_notes(secs: f64) -> Vec<[f32; 2]> {
    (0..(secs * SR) as usize)
        .map(|i| {
            let t = i as f64 / SR;
            let (a, b) = ((std::f64::consts::TAU * 80. * t).sin(), (std::f64::consts::TAU * 220. * t + 0.7).sin());
            [(0.3 * a + 0.2 * b) as f32, (0.25 * a - 0.15 * b) as f32]
        })
        .collect()
}

pub fn peak(x: &[[f32; 2]]) -> f32 {
    x.iter().fold(0f32, |m, s| m.max(s[0].abs()).max(s[1].abs()))
}

fn songs() -> Vec<(String, Vec<[f32; 2]>)> {
    let Ok(dir) = std::env::var("NF_SONGS") else { return Vec::new() };
    let mut l: Vec<_> = std::fs::read_dir(&dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "wav")).collect();
    l.sort();
    l.iter().map(|p| (p.file_stem().unwrap().to_string_lossy().to_string(), read_wav(&p.to_string_lossy()))).collect()
}

/// Each tool's settings, as the app sends them.
pub fn settings() -> Vec<(&'static str, Vec<(&'static str, Value)>)> {
    vec![
        ("Crossfeed", vec![("Light", fx(json!({ "cross": "Light" }))), ("Strong", fx(json!({ "cross": "Strong" })))]),
        ("Clarity", vec![("On", fx(json!({ "clarity": true })))]),
        ("Loudness at low volume", vec![("On", fx(json!({ "lowvol": 0. })))]), // (at full volume: nothing — at lower ones below)
        ("Night mode", vec![("On", fx(json!({ "night": true })))]),
        ("Singer close", vec![("In front", fx(json!({ "near": "In front" }))), ("At your ear", fx(json!({ "near": "At your ear" })))]),
        ("Feel the bass", vec![("Light", fx(json!({ "bass": "Light" }))), ("Strong", fx(json!({ "bass": "Strong" })))]),
    ]
}

/// A low-pass, 8th order (four of the cookbook's at Q 0.54, 1.31, 0.6, 0.9: near enough a brick wall), each ear.
fn brick(x: &[[f32; 2]], hz: f64) -> Vec<[f32; 2]> {
    let w = std::f64::consts::TAU * hz / SR;
    let (s, c) = w.sin_cos();
    let mut f: Vec<[Bi; 2]> = [0.51, 0.6, 0.9, 2.56]
        .iter()
        .map(|&q| {
            let al = s / (2. * q);
            let b = Bi { b: [(1. - c) / 2. / (1. + al), (1. - c) / (1. + al), (1. - c) / 2. / (1. + al)], a: [-2. * c / (1. + al), (1. - al) / (1. + al)], z: [0.; 2] };
            [b, b]
        })
        .collect();
    x.iter()
        .map(|v| {
            let mut o = [v[0] as f64, v[1] as f64];
            for st in f.iter_mut() {
                for ch in 0..2 {
                    o[ch] = st[ch].run(o[ch]);
                }
            }
            [o[0] as f32, o[1] as f32]
        })
        .collect()
}

/// Where the kick detector (feel.rs, as the graph runs it) jumps: seconds.
fn kicks_found(x: &[[f32; 2]]) -> Vec<f64> {
    let mut k = crate::feel::Kick::new(SR);
    let (mut out, mut found) = (Vec::new(), Vec::new());
    for (i, s) in x.iter().enumerate() {
        k.run((s[0] + s[1]) as f64 * 0.5, &mut found);
        out.extend(found.drain(..).filter(|f| !f.fin && !f.light).map(|f| (i + 1 - f.back) as f64 / SR));
    }
    out
}

/// Renders a list of jobs (NF_JOBS, a JSON file): each a WAV in, the volume, the computer's own volume (dB down), the
/// commands at their seconds (fx ones filled in as the app sends them), and where what's heard goes (32-bit WAV) — and
/// what the controller was told, each 10 ms. For the numbers worked out outside (python, n11/six/measure.py).
/// (a test: the master holding nothing back — what reaches it, to weigh how much it holds back)
pub static OPEN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[test]
#[ignore]
fn six_jobs() {
    let jobs: Value = serde_json::from_str(&std::fs::read_to_string(std::env::var("NF_JOBS").expect("NF_JOBS")).unwrap()).unwrap();
    for j in jobs.as_array().unwrap() {
        let song = read_wav(j["in"].as_str().unwrap());
        let vol = j["vol"].as_f64().unwrap_or(1.);
        SYS_DOWN.store(((j["sys"].as_f64().unwrap_or(0.) / 40.).clamp(0., 1.) as f32).to_bits(), Relaxed);
        OPEN.store(j["open"].as_bool().unwrap_or(false), Relaxed);
        let cmds: Vec<(f64, Value)> = j["cmds"].as_array().unwrap().iter().map(|c| (c[0].as_f64().unwrap(), if c[1]["op"].is_null() { fx(c[1].clone()) } else { c[1].clone() })).collect();
        let secs = j["secs"].as_f64().unwrap_or(song.len() as f64 / SR);
        let (out, f) = render(&song, vol, &cmds, secs);
        write_wav32(j["out"].as_str().unwrap(), &out);
        if let Some(p) = j["felt"].as_str() {
            let ev: Vec<String> = f.ev.iter().map(|t| format!("{t:.4}")).collect();
            let rows: Vec<String> = f.big.iter().zip(&f.small).map(|(b, s)| format!("{b:.3} {s:.3}")).collect();
            std::fs::write(p, format!("ms\nev {}\n{}", ev.join(" "), rows.join("\n"))).unwrap();
        }
        println!("{}", j["out"]);
    }
    SYS_DOWN.store(0, Relaxed);
    OPEN.store(false, Relaxed);
}

// Singer close on the researcher's stems: the whole song through Near, and its voice and music each heard as the song's
// Near has them (the same mask, gains and fades), to weigh what it does to each: NF_STEMS = the folder of
// stem_mix/voice/music.wav, the outputs there as stem_<1|2>_<mix|voice|music>.wav
#[test]
#[ignore]
fn near_stems() {
    let dir = std::env::var("NF_STEMS").expect("NF_STEMS");
    let rd = |n: &str| read_wav(&format!("{dir}/stem_{n}.wav"));
    let (mix, voice, music) = (rd("mix"), rd("voice"), rd("music"));
    for how in [1u32, 2] {
        let (mut lead, mut fv, mut fm) = (crate::fx::near::Near::new(SR), crate::fx::near::Near::new(SR), crate::fx::near::Near::new(SR));
        lead.set(how);
        fv.set(how);
        fm.set(how);
        let mut outs = [vec![], vec![], vec![]];
        for i in 0..mix.len() {
            let a = lead.run(mix[i][0] as f64, mix[i][1] as f64);
            fv.follow(&lead);
            fm.follow(&lead);
            let b = fv.run(voice[i][0] as f64, voice[i][1] as f64);
            let c = fm.run(music[i][0] as f64, music[i][1] as f64);
            for (o, x) in outs.iter_mut().zip([a, b, c]) {
                o.push([x.0 as f32, x.1 as f32]);
            }
        }
        for (o, n) in outs.iter().zip(["mix", "voice", "music"]) {
            write_wav32(&format!("{dir}/stem_{how}_{n}.wav"), o);
        }
    }
}

#[test]
#[ignore]
fn tools_on_real_songs() {
    let songs = songs();
    assert!(!songs.is_empty(), "NF_SONGS: a folder of WAVs");
    let mut text = String::new();
    let mut say = |s: String| {
        println!("{s}");
        text += &s;
        text += "\n";
    };
    let bands = |a: &Spec, b: &Spec| BANDS.iter().map(|&(lo, hi)| format!("{:+.1}", b.db(lo, hi) - a.db(lo, hi))).collect::<Vec<_>>().join(" ");
    let mono = |x: &[[f32; 2]]| x.iter().map(|s| [(s[0] + s[1]) * 0.5; 2]).collect::<Vec<_>>();
    say(format!("bands (Hz): {}", BANDS.iter().map(|b| format!("{}-{}", b.0, b.1)).collect::<Vec<_>>().join(" ")));
    for (name, song) in &songs {
        let secs = song.len() as f64 / SR;
        let (off, _) = render(song, 1., &[(0., fx(json!({})))], secs);
        let (so, lo) = (spec(&off[24000..]), lufs(&off[24000..]));
        let bo = blocks(&off[24000..]);
        let mo = lufs(&mono(&off[24000..]));
        say(format!("== {name}: {lo:.2} LUFS, peak {:.3}, range (block P95-P10) {:.1} dB, corr {:.2}, mid/side {:.1} dB", peak(&off), pct(&bo, 0.95) - pct(&bo, 0.1), so.corr(20., 20000.), so.mid_side(20., 20000.)));
        for (tool, sets) in settings() {
            for (choice, v) in sets {
                let (on, _) = render(song, 1., &[(0., v.clone())], secs);
                let s = spec(&on[24000..]);
                let b = blocks(&on[24000..]);
                let l = lufs(&on[24000..]);
                say(format!(
                    "  {tool} {choice}: level {:+.2} dB | peak {:.3} | bands {} | range {:.1} | corr {:.2} | mid/side {:.1} | L/R {:+.1} | both ears as one {:+.2} dB | sides under 700 Hz {:+.1} dB",
                    l - lo,
                    peak(&on),
                    bands(&so, &s),
                    pct(&b, 0.95) - pct(&b, 0.1),
                    s.corr(20., 20000.),
                    s.mid_side(20., 20000.),
                    s.lr_db(250., 5000.),
                    (lufs(&mono(&on[24000..])) - mo) - (l - lo),
                    s.side_db(20., 700.) - so.side_db(20., 700.)
                ));
                // (the song 6 dB down, as a levelled one comes: the tool's own change, the master's ceiling far off)
                let half: Vec<[f32; 2]> = song.iter().map(|s| [s[0] * 0.5, s[1] * 0.5]).collect();
                let (h0, _) = render(&half, 1., &[(0., fx(json!({})))], secs);
                let (h1, _) = render(&half, 1., &[(0., v.clone())], secs);
                let (s0, s1) = (spec(&h0[24000..]), spec(&h1[24000..]));
                let sides: Vec<String> = [(20., 300.), (300., 1000.), (1000., 3000.), (3000., 20000.)].iter().map(|&(a, z)| format!("{:+.1}", s1.side_db(a, z) - s0.side_db(a, z))).collect();
                say(format!("    6 dB down: level {:+.2} dB | bands {} | sides by band (20-300-1k-3k-20k) {}", lufs(&h1[24000..]) - lufs(&h0[24000..]), bands(&s0, &s1), sides.join(" ")));
            }
        }
    }
    // everything at once — the equalizer (+6 dB of bass, as a style's preset can), 360 sound and the six tools — on each
    // song, at full volume and at 70 %: never past the ceiling, nothing broken, the kicks found alike
    for ((name, song), (shown, vol)) in songs.iter().flat_map(|s| [(s, (100, 1.)), (s, (70, 10f64.powf(-30. * 0.03)))]) {
        let secs = song.len() as f64 / SR;
        let eq = json!({ "op": "eq", "on": true, "g": [6, 4, 0, 0, 0, 0, 0, 0, 2, 3] });
        let all = fx(json!({ "space": "Wide", "cross": "Strong", "clarity": true, "lowvol": (-20. * vol.log10() / 40.), "night": true, "near": "In front", "bass": "Strong" }));
        let (out, f) = render(song, vol, &[(0., eq), (0., all)], secs);
        let bad = out.iter().filter(|s| !s[0].is_finite() || !s[1].is_finite()).count();
        say(format!("== all at once on {name} ({shown} % on the volume): peak {:.3} (ceiling 0.966), {bad} broken samples, {:.1} LUFS, {} kicks felt", peak(&out), lufs(&out[24000..]), f.ev.len()));
    }
    // switching on and off over two low notes: the most energy above 4 kHz around each switch (a click shows there)
    let notes = low_notes(3.);
    let (still, _) = render(&notes, 1., &[(0., fx(json!({})))], 3.);
    say(format!("== clicks: all off, {:.0} dB", hf_burst(&still, 0.4, 2.6)));
    for (tool, sets) in settings() {
        for (choice, v) in sets {
            let v = if tool == "Loudness at low volume" { fx(json!({ "lowvol": 0.5 })) } else { v };
            let (sw, _) = render(&notes, 1., &[(0., fx(json!({}))), (1., v.clone()), (2., fx(json!({})))], 3.);
            say(format!("  {tool} {choice}: on {:.0} dB, off {:.0} dB, held on {:.0} dB", hf_burst(&sw, 0.95, 1.1), hf_burst(&sw, 1.95, 2.1), hf_burst(&sw, 1.3, 1.9)));
        }
    }
    for (name, song) in &songs {
        let secs = song.len() as f64 / SR;
        // Night mode: on a dynamic song (parts at 0, -20, -8, -26, -4, -14 dB), its range at full and at 30 % volume
        let dy = dynamic(song, &[0., -20., -8., -26., -4., -14.]);
        let parts = |x: &[[f32; 2]], d: usize| (0..6).map(|k| lufs(&x[(k * 4 + 1) * 48000 + d..((k * 4 + 4) * 48000 + d).min(x.len())])).collect::<Vec<f64>>();
        let row = |v: &[f64]| v.iter().map(|v| format!("{v:.1}")).collect::<Vec<_>>().join(" ");
        for vol in [1., 0.3] {
            let (off, _) = render(&dy, vol, &[(0., fx(json!({})))], secs);
            let (on, _) = render(&dy, vol, &[(0., fx(json!({ "night": true })))], secs);
            let d = lag(&off, &on, 2000);
            let (a, b) = (parts(&off, 0), parts(&on, d));
            say(format!("== night {name} volume {:.0} %: parts off {} | on {} | range {:.1} -> {:.1} dB", vol * 100., row(&a), row(&b), pct(&a, 1.) - pct(&a, 0.), pct(&b, 1.) - pct(&b, 0.)));
        }
        // … pumping on the song itself; and a loud part straight after a quiet one (8 s at -30 dB): how far over where it
        // settles, and how soon it's within 1 dB of it
        let (off, _) = render(song, 1., &[(0., fx(json!({})))], secs);
        let (on, _) = render(song, 1., &[(0., fx(json!({ "night": true })))], secs);
        let g = gains(&off[48000..], &on[48000..], lag(&off, &on, 2000));
        say(format!("   pumping: {:.2} dB (gain P5 {:.1} P95 {:.1})", pumping(&g), pct(&g, 0.05), pct(&g, 0.95)));
        let st = dynamic(song, &[-30., -30., 0., 0., 0., 0.]);
        let (off, _) = render(&st, 1., &[(0., fx(json!({})))], secs);
        let (on, _) = render(&st, 1., &[(0., fx(json!({ "night": true })))], secs);
        let g = gains(&off, &on, 0);
        let settled = pct(&g[1100..1400], 0.5);
        let over: Vec<f64> = g[800..900].iter().map(|x| x - settled).collect();
        let within = over.iter().rposition(|&x| x > 1.).map_or(0, |i| i + 1) * 10;
        say(format!("   after a quiet part: at most {:+.1} dB over where it settles ({settled:+.1} dB), within 1 dB after {within} ms", over.iter().cloned().fold(f64::MIN, f64::max)));
        // Loudness at low volume: at 50 %, 70 % and 90 % on the volume (-30, -18, -6 dB) against off there, as the app sends it
        for shown in [50., 70., 90.] {
            let vol = 10f64.powf((shown - 100.) * 0.03);
            let amount = (-20. * vol.log10() / 40.).clamp(0., 1.);
            let (off3, _) = render(song, vol, &[(0., fx(json!({})))], secs);
            let (on3, _) = render(song, vol, &[(0., fx(json!({ "lowvol": amount })))], secs);
            let (s0, s1) = (spec(&off3[24000..]), spec(&on3[24000..]));
            say(format!("   low volume at {shown:.0} %: level {:+.2} dB | bands {}", lufs(&on3[24000..]) - lufs(&off3[24000..]), bands(&s0, &s1)));
        }
        // Clarity: the song squeezed as a stream is (nothing over 16 kHz): how much of what's over it comes back; and the
        // song at -45 dB (a quiet part): what it adds there
        let sq = brick(song, 15500.);
        let (a, _) = render(&sq, 1., &[(0., fx(json!({})))], secs);
        let (b, _) = render(&sq, 1., &[(0., fx(json!({ "clarity": true })))], secs);
        let (sa, sb, sw) = (spec(&a[24000..]), spec(&b[24000..]), spec(&off[24000..]));
        say(format!("   clarity on a squeezed copy: 16-21 kHz {:.1} dB under the whole song -> {:.1} dB under | 10-16 kHz {:+.1} dB | 2.5-10 kHz {:+.1} dB", sw.db(16000., 21000.) - sa.db(16000., 21000.), sw.db(16000., 21000.) - sb.db(16000., 21000.), sb.db(10000., 16000.) - sa.db(10000., 16000.), sb.db(2500., 10000.) - sa.db(2500., 10000.)));
        let quiet: Vec<[f32; 2]> = song.iter().map(|s| [s[0] * 0.0056, s[1] * 0.0056]).collect();
        let (a, _) = render(&quiet, 1., &[(0., fx(json!({})))], secs);
        let (b, _) = render(&quiet, 1., &[(0., fx(json!({ "clarity": true })))], secs);
        let (sa, sb) = (spec(&a[24000..]), spec(&b[24000..]));
        say(format!("   clarity on the song at -45 dB: 10-21 kHz {:+.1} dB", sb.db(10000., 21000.) - sa.db(10000., 21000.)));
        // Feel the bass: each kick heard (the lows' rise, on time) and where it's found
        let (heard, found) = (beats(song), kicks_found(song));
        let near: Vec<f64> = heard.iter().filter_map(|b| found.iter().map(|f| f - b).filter(|d| (-0.03..0.1).contains(d)).fold(None, |m: Option<f64>, d| Some(m.map_or(d, |m| if d.abs() < m.abs() { d } else { m })))).collect();
        let extra = found.iter().filter(|f| !heard.iter().any(|b| (*f - b).abs() < 0.1)).count();
        let ms: Vec<f64> = near.iter().map(|d| d * 1000.).collect();
        let quiet: Vec<[f32; 2]> = song.iter().map(|s| [s[0] * 0.0316, s[1] * 0.0316]).collect();
        say(format!("   kicks at 50 % on the volume: {} found with the volume taken out, {} as it was", found.len(), kicks_found(&quiet).len()));
        say(format!("   kicks: {} heard, {} found on time (median {:+.0} ms after it starts, 90 % within {:+.0} ms), {extra} found where none is heard", heard.len(), near.len(), if ms.is_empty() { 0. } else { pct(&ms, 0.5) }, if ms.is_empty() { 0. } else { pct(&ms, 0.9) }));
    }
    if let Ok(dir) = std::env::var("NF_CLIPS") {
        let _ = std::fs::write(format!("{dir}/numbers.txt"), &text);
    }
}

/// 20 s to listen to for each tool: off first, then each of its settings in turn, switched while it plays (Loudness
/// at low volume at 70 % on the volume, both halves; Night mode over loud and quiet parts; Feel the bass: a soft tick
/// where the controller is told to rumble).
#[test]
#[ignore]
fn clips_to_listen() {
    let songs = songs();
    let dir = std::env::var("NF_CLIPS").expect("NF_CLIPS: where the clips go");
    let pick = |n: usize| &songs[n % songs.len()];
    let mut n = 0;
    for (tool, sets) in settings() {
        let (name, song) = pick(n);
        n += 1;
        let each = 20. / (sets.len() + 1) as f64;
        let vol = if tool == "Loudness at low volume" { 10f64.powf(-30. * 0.03) } else { 1. };
        let mut cmds = vec![(0., fx(json!({})))];
        for (i, (_, v)) in sets.iter().enumerate() {
            let v = if tool == "Loudness at low volume" { fx(json!({ "lowvol": (-20. * vol.log10() / 40.).clamp(0., 1.) })) } else { v.clone() };
            cmds.push((each * (i + 1) as f64, v));
        }
        // (Night mode over a song with loud and quiet parts: 0, -20, -8, -26, -4 dB, 4 s each)
        let song = if tool == "Night mode" { dynamic(song, &[0., -20., -8., -26., -4., -14.]) } else { song.clone() };
        let (mut out, f) = render(&song[..(20.5 * SR) as usize], vol, &cmds, 20.);
        if tool == "Feel the bass" {
            // (a soft tick where each kick's felt, as it's heard: the output's own 10 ms on)
            for &t in &f.ev {
                let at = ((t + 0.01) * SR) as usize;
                for j in 0..240.min(out.len().saturating_sub(at)) {
                    let t = j as f64 / SR;
                    let tick = (0.25 * (std::f64::consts::TAU * 2500. * t).sin() * (-t * 300.).exp()) as f32;
                    out[at + j] = [out[at + j][0] + tick, out[at + j][1] + tick];
                }
            }
        }
        let file = format!("{dir}/{}.wav", tool.to_lowercase().replace(' ', "-"));
        write_wav(&file, &out);
        println!("{file}: {name}, off then {}", sets.iter().map(|s| s.0).collect::<Vec<_>>().join(", then "));
    }
}

// 360 sound turned on and off over the two low notes (Orbit, and Wander as it always was): no click as it comes or
// goes — no more energy above 4 kHz around a switch than a whisper, no step between two samples past the notes' own —
// and pink noise as loud while Orbit is on as before and after it (each 400 ms within 1 dB)
#[test]
fn space_comes_and_goes_without_a_click() {
    let notes = low_notes(3.);
    for kind in ["Orbit", "Wander"] {
        let (sw, _) = render(&notes, 1., &[(0., fx(json!({}))), (1., fx(json!({ "space": kind }))), (2., fx(json!({})))], 3.);
        let (on, off, held) = (hf_burst(&sw, 0.95, 1.15), hf_burst(&sw, 1.95, 2.15), hf_burst(&sw, 1.3, 1.9));
        let step = sw.windows(2).map(|w| (w[1][0] - w[0][0]).abs().max((w[1][1] - w[0][1]).abs())).fold(0f32, f32::max);
        let text = format!("{kind}: on {on:.0} dB, off {off:.0} dB (held on {held:.0} dB), most step {step}");
        println!("{text}");
        assert!(on < -75. && off < -75. && step < 0.02, "{text}");
    }
    let (mut b, mut seed) = ([0f64; 3], 7u64);
    let pink: Vec<[f32; 2]> = (0..(6. * SR) as usize)
        .map(|_| {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let w = (seed >> 33) as f64 / (1u64 << 31) as f64 - 0.5;
            b = [0.99765 * b[0] + w * 0.0990460, 0.96300 * b[1] + w * 0.2965164, 0.57000 * b[2] + w * 1.0526913];
            [((b[0] + b[1] + b[2] + w * 0.1848) * 0.12) as f32; 2]
        })
        .collect();
    let (sw, _) = render(&pink, 1., &[(0., fx(json!({}))), (2., fx(json!({ "space": "Orbit" }))), (4., fx(json!({})))], 6.);
    let bl = blocks(&sw);
    let most = bl[10..].iter().map(|v| (v - bl[10]).abs()).fold(0f64, f64::max);
    let text = format!("pink, Orbit on at 2 s and off at 4 s: {}", bl[10..].iter().map(|v| format!("{v:.1}")).collect::<Vec<_>>().join(" "));
    println!("{text}");
    assert!(most < 1., "{text}");
}

// Orbit with everything else on — the equalizer (a style's +6 dB of bass), Night mode, Singer close, Clarity, Loudness at
// low volume, Feel the bass — at full volume and at 70 %: nothing broken, never past the ceiling, about as loud as Orbit
// alone with the same tools' change; and Crossfeed and Singer close, asked for, stay out of the way of 360 sound
#[test]
fn orbit_with_every_tool() {
    let song = test_sound(6.);
    let mono: Vec<[f32; 2]> = song.iter().map(|s| [(s[0] + s[1]) * 0.5; 2]).collect();
    for vol in [1., 10f64.powf(-30. * 0.03)] {
        let eq = json!({ "op": "eq", "on": true, "g": [6, 4, 0, 0, 0, 0, 0, 0, 2, 3] });
        let tools = json!({ "cross": "Strong", "clarity": true, "lowvol": (-20. * vol.log10() / 40.), "night": true, "near": "In front", "bass": "Strong" });
        let all = |space: &str| { let mut v = fx(tools.clone()); v["space"] = json!(space); v };
        let (with, _) = render(&song, vol, &[(0., eq.clone()), (0., all("Orbit"))], 6.);
        // (Singer close isn't run with 360 sound, which places the voice itself: matched against the song without it)
        let mut off = all("Off");
        off["near"] = json!("Off");
        let (without, _) = render(&song, vol, &[(0., eq.clone()), (0., off)], 6.);
        let (alone, _) = render(&song, vol, &[(0., fx(json!({ "space": "Orbit" })))], 6.);
        let (dry, _) = render(&song, vol, &[(0., fx(json!({})))], 6.);
        let broken = with.iter().filter(|s| !s[0].is_finite() || !s[1].is_finite()).count();
        let (a, b, c, d) = (lufs(&with[48000..]), lufs(&without[48000..]), lufs(&alone[48000..]), lufs(&dry[48000..]));
        let text = format!("volume {vol:.3}: peak {:.3}, {broken} broken; all with Orbit {a:.1} LUFS, all without {b:.1}, Orbit alone {c:.1}, nothing {d:.1}", peak(&with));
        assert!(broken == 0 && peak(&with) <= 0.97 && ((a - b) - (c - d)).abs() < 1.5, "{text}");
        // (Crossfeed and Singer close with 360 sound: not run — the song as Orbit alone makes it, mono stays mono)
        let (m, _) = render(&mono, vol, &[(0., fx(json!({ "space": "Orbit", "cross": "Strong", "near": "In front" })))], 6.);
        let (m0, _) = render(&mono, vol, &[(0., fx(json!({ "space": "Orbit" })))], 6.);
        assert!(m.iter().zip(&m0).all(|(x, y)| x == y), "{text}: Crossfeed or Singer close ran with 360 sound");
    }
}

// a song's end, then silence, through every tool: none works on numbers too small for the processor to hold as others (its
// own mark of having met one: MXCSR's second bit)
#[cfg(target_arch = "x86_64")]
#[test]
fn a_silence_holds_no_tiny_numbers() {
    let mut song = test_sound(1.);
    song.extend(vec![[0f32; 2]; 5 * SR as usize]);
    let eq = json!({ "op": "eq", "on": true, "g": [6, 5, 3, 1, 0, 0, 2, 4, 5, 6] });
    let hp = json!({ "op": "hp", "pre": -6., "f": [["lowshelf", 105., 6.4, 0.7], ["peaking", 200., -2.4, 1.2]] });
    let tools = fx(json!({ "space": "Around", "clarity": true, "lowvol": 0.3, "night": true, "bass": "Strong" }));
    let mood = json!({ "op": "mood", "dream": "Dream", "drift": 0.5, "profile": "Gaming" });
    for cmds in [vec![eq, hp, mood], vec![tools], vec![fx(json!({ "space": "Orbit" }))], vec![fx(json!({ "near": "At your ear", "cross": "Strong", "sing": 1 }))]] {
        let mut v = 0u32;
        unsafe { std::arch::asm!("stmxcsr [{0}]", "and dword ptr [{0}], -64", "ldmxcsr [{0}]", in(reg) &mut v) };
        render(&song, 0.5, &cmds.into_iter().map(|c| (0., c)).collect::<Vec<_>>(), 6.);
        unsafe { std::arch::asm!("stmxcsr [{0}]", in(reg) &mut v) };
        assert_eq!(v & 2, 0);
    }
}

/// A plain stereo test sound (pc/src/eq.rs's): a pluck and a voice on the left, a shaker and a pad on the right, the
/// bass and the voice in the middle.
pub fn test_sound(secs: f64) -> Vec<[f32; 2]> {
    let tau = std::f64::consts::TAU;
    (0..(secs * SR) as usize)
        .map(|i| {
            let t = i as f64 / SR;
            let pluck = (tau * [440., 554.37, 659.25, 554.37][(t * 4.) as usize % 4] * t).sin() * (-(t % 0.25) * 12.).exp();
            let mut z = (i as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15);
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            let shaker = (((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64 - 0.5) * (-(t % 0.125) * 40.).exp();
            let pad = (tau * 329.63 * t).sin() * 0.5 + (tau * 392. * t).sin() * 0.3;
            let voice: f64 = (1..6).map(|h| (tau * 196. * h as f64 * t + 0.3 * (tau * 5. * t).sin()).sin() / h as f64).sum();
            let bass = (tau * 55. * t).sin();
            [(0.6 * (0.35 * pluck + 0.2 * voice + 0.2 * bass)) as f32, (0.6 * (0.6 * shaker + 0.15 * pad + 0.2 * voice + 0.2 * bass)) as f32]
        })
        .collect()
}
