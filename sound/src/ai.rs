// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// Sing's AI voice remover, in the engine: Spleeter's two nets (the AI karaoke pack's, handed over by the page: "ai-model")
// run by Windows' own ML (Windows.AI.MachineLearning, in every Windows 10/11: ~70 ms a part on the processor, where the
// page's worker took seconds), karaoke.js's math line for line. The song decoded again by the engine itself at 44.1 kHz
// ("ai-song": the player's own address or file); its parts (11.9 s: the model's 512 frames) made from where it plays,
// on to the end, then the start — each straight into the engine's AI parts (as "aipart" files made them), the page told
// ("ai-part") so it shows the progress and switches to them. A seek: from there ("ai-song" again). The song's sound
// never leaves the computer. Where the page hands over SCNet as well (its authors' MIT code and checkpoint, made one
// net by tools/scnet-export.py) and Windows' ML takes it: that instead — it hears the whole sound, where Spleeter hears
// how loud each pitch is up to 11 kHz. On Linux and Android the same, its nets run by ONNX Runtime's own library
// (ort.rs) where the app has it. A computer too slow for SCNet — its parts not made in time for the song — or one it
// doesn't run on: Spleeter's after all (SLOW, and run).
use serde_json::json;
use std::sync::{mpsc, Arc};

// the nets run: Windows' own ML on the processor, or the graphics card (DirectML)
#[cfg(windows)]
mod ml {
    use windows::core::{Interface, HSTRING};
    use windows::AI::MachineLearning::*;
    pub type Result<T> = windows::core::Result<T>;
    pub const GPU: bool = true;

    pub struct Net {
        m: LearningModel,
        s: LearningModelSession,
        i: HSTRING,
        o: HSTRING,
        shape: Vec<i64>,
    }

    fn session(m: &LearningModel, kind: LearningModelDeviceKind) -> Result<LearningModelSession> {
        LearningModelSession::CreateFromModelOnDevice(m, &LearningModelDevice::Create(kind)?)
    }

    pub fn init() {
        unsafe {
            let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
        }
    }

    pub fn net(path: &str, shape: &[i64]) -> Result<Net> {
        let m = LearningModel::LoadFromFilePath(&HSTRING::from(path))?;
        let i = m.InputFeatures()?.GetAt(0)?.Name()?;
        let o = m.OutputFeatures()?.GetAt(0)?.Name()?;
        Ok(Net { s: session(&m, LearningModelDeviceKind::Cpu)?, m, i, o, shape: shape.to_vec() })
    }

    pub fn on_gpu(n: &Net) -> Result<Net> {
        Ok(Net { m: n.m.clone(), s: session(&n.m, LearningModelDeviceKind::DirectXHighPerformance)?, i: n.i.clone(), o: n.o.clone(), shape: n.shape.clone() })
    }

    // (a session let go, its memory given back at once; and made afresh — see run)
    pub fn rest(n: &Net) {
        let _ = n.s.Close();
    }
    pub fn wake(n: &mut Net) {
        if let Ok(s) = session(&n.m, LearningModelDeviceKind::Cpu) {
            n.s = s;
        }
    }

    pub fn infer(n: &Net, x: &[f32]) -> Result<Vec<f32>> {
        let b = LearningModelBinding::CreateFromSession(&n.s)?;
        let t = TensorFloat::CreateFromArray(&windows_collections::IIterable::<i64>::from(n.shape.clone()), x)?;
        b.Bind(&n.i, &t)?;
        let r = n.s.Evaluate(&b, &HSTRING::from("sing"))?;
        let v = r.Outputs()?.Lookup(&n.o)?.cast::<TensorFloat>()?.GetAsVectorView()?;
        let mut out = vec![0f32; v.Size()? as usize];
        v.GetMany(0, &mut out)?;
        Ok(out)
    }
}
#[cfg(not(windows))]
#[path = "ort.rs"]
mod ml;
#[cfg(target_os = "linux")]
pub use ml::available;
use ml::Net;

const N: usize = 4096;
const HOP: usize = 1024;
const F: usize = 1024;
const T: usize = 512;
const B: usize = N / 2 + 1;
const SEG: usize = T * HOP;
const EPS: f32 = 1e-10;
// SCNet's: a part made in quarters (PIECE: what it needs at once grows with what it hears — a whole part with 1.5 s
// more each side took ~1.7 GB on Windows' processor, a half with 0.74 s ~0.8 GB, a quarter ~0.45 GB; the voice 16.8,
// 16.6, 16.2 dB clean), each heard with CTX more each side (its edges as well made as its middle: not kept), SPAD of
// silence after (SCNet's own: its frames an even number), ST frames — the length its net was made for
const PIECE: usize = SEG / 4;
const CTX: usize = 32768;
const SL: usize = PIECE + 2 * CTX;
const SPAD: usize = 1024;
const ST: usize = (SL + SPAD) / HOP + 1;
// SCNet too slow for a computer: a piece taking the net longer (ms) than two thirds of the time it plays for — a part,
// 11.9 s of the song, more than ~8 s to make: slower than that and from where Sing's turned on, a song's third part
// isn't ready when it's wanted (at 12 s none ever is, and the filters are all that's heard). Spleeter's then, many times
// lighter: see run
const SLOW: f64 = PIECE as f64 / crate::AI_SR * 1000. * 2. / 3.;

pub enum Job {
    Model(String, String, String), // (SCNet's net, or "": Spleeter's two, the voice's and the music's)
    Song { song: serde_json::Value, url: String, from: i64 }, // (the page's id for it, said back as it came: a number, mostly)
    Stop,  // (the song's work dropped: another song comes)
    Sleep, // (Sing off: all the AI holds let go)
}

// a part made: the music's left, its right, the voice; the nets' own time (ms); what they heard, and said
type Part = (Vec<f32>, Vec<f32>, Vec<f32>, f64, Vec<f32>, Vec<Vec<f32>>);

// the same nets on the graphics card (DirectML, the quickest one there is), readied — their first run builds its
// shaders, ~1.7 s (SCNet's: ~4.5 s) — checked against what the processor's said on the song's own part (y): how far apart they come out,
// on average and at most (Spleeter's: the voice's share, its soft mask, 0 to 1; SCNet's: as a share of the voice's
// own size); and timed (ms, all its nets)
fn gpu(nets: &[Net], x: &[f32], y: &[Vec<f32>]) -> ml::Result<(Vec<Net>, f64, f32, f32)> {
    let g = nets.iter().map(ml::on_gpu).collect::<ml::Result<Vec<_>>>()?;
    let gy = g.iter().map(|n| ml::infer(n, x)).collect::<ml::Result<Vec<_>>>()?;
    let (mean, max) = if let ([cv, ca], [gv, ga]) = (y, &gy[..]) {
        let share = |v: f32, a: f32| (v * v + EPS / 2.) / (v * v + a * a + EPS);
        let d: Vec<f32> = (0..cv.len()).map(|i| (share(cv[i], ca[i]) - share(gv[i], ga[i])).abs()).collect();
        (d.iter().sum::<f32>() / d.len() as f32, d.iter().fold(0f32, |m, v| m.max(*v)))
    } else {
        let (c, d) = (&y[0], &gy[0]);
        let (size, top) = (c.iter().map(|v| v.abs() as f64).sum::<f64>().max(1e-12), c.iter().fold(1e-12f32, |m, v| m.max(v.abs())));
        let diff = c.iter().zip(d).map(|(a, b)| (a - b).abs() as f64).sum::<f64>();
        ((diff / size) as f32, c.iter().zip(d).fold(0f32, |m, (a, b)| m.max((a - b).abs())) / top)
    };
    let t = std::time::Instant::now();
    for n in &g {
        ml::infer(n, x)?;
    }
    Ok((g, t.elapsed().as_secs_f64() * 1000., mean, max))
}

// karaoke.js's FFT: radix 2, in place (inv: the inverse, unscaled), and its periodic Hann
struct Fft {
    rev: Vec<usize>,
    wc: Vec<f64>,
    ws: Vec<f64>,
    win: Vec<f64>,
}

impl Fft {
    fn new() -> Self {
        let bits = N.trailing_zeros();
        let rev = (0..N).map(|i| (0..bits).fold(0, |r, b| (r << 1) | ((i >> b) & 1))).collect();
        let wc = (0..N / 2).map(|i| (2. * std::f64::consts::PI * i as f64 / N as f64).cos()).collect();
        let ws = (0..N / 2).map(|i| (2. * std::f64::consts::PI * i as f64 / N as f64).sin()).collect();
        let win = (0..N).map(|i| 0.5 - 0.5 * (2. * std::f64::consts::PI * i as f64 / N as f64).cos()).collect();
        Self { rev, wc, ws, win }
    }
    fn run(&self, re: &mut [f64], im: &mut [f64], inv: bool) {
        for i in 0..N {
            let j = self.rev[i];
            if j > i {
                re.swap(i, j);
                im.swap(i, j);
            }
        }
        let sg = if inv { 1. } else { -1. };
        let mut size = 2;
        while size <= N {
            let (half, step) = (size / 2, N / size);
            for i in (0..N).step_by(size) {
                for j in 0..half {
                    let (a, b, k) = (i + j, i + j + half, j * step);
                    let (c, s) = (self.wc[k], sg * self.ws[k]);
                    let (tr, ti) = (re[b] * c - im[b] * s, re[b] * s + im[b] * c);
                    re[b] = re[a] - tr;
                    im[b] = im[a] - ti;
                    re[a] += tr;
                    im[a] += ti;
                }
            }
            size <<= 1;
        }
    }
}

// one frame of the song (it starts N samples in: padded with silence, as Spleeter pads it), both sides at once: their
// spectra into l and r (B bins, re/im interleaved)
fn frame(fft: &Fft, re: &mut [f64], im: &mut [f64], l: &[f32], r: &[f32], f: i64, ol: &mut [f32], or: &mut [f32]) {
    let at = f * HOP as i64 - N as i64;
    for i in 0..N {
        let j = at + i as i64;
        let ok = j >= 0 && (j as usize) < l.len();
        re[i] = if ok { l[j as usize] as f64 * fft.win[i] } else { 0. };
        im[i] = if ok { r[j as usize] as f64 * fft.win[i] } else { 0. };
    }
    fft.run(re, im, false);
    for k in 0..B {
        let j = (N - k) % N;
        ol[2 * k] = ((re[k] + re[j]) / 2.) as f32;
        ol[2 * k + 1] = ((im[k] - im[j]) / 2.) as f32;
        or[2 * k] = ((im[k] + im[j]) / 2.) as f32;
        or[2 * k + 1] = ((re[j] - re[k]) / 2.) as f32;
    }
}

// a part: its frames' spectra, the two nets' guesses at each side's voice and music, each a share of the song (Spleeter's
// soft masks; above the model's 11 kHz, the music's share as it was up to there on average, so the cymbals' air stays),
// and back to sound: (the music's left, its right, the voice), as karaoke.js returns them
fn part(fft: &Fft, nets: &[Net], l: &[f32], r: &[f32], p: i64) -> ml::Result<Part> {
    let f0 = p * T as i64;
    let (mut re, mut im) = (vec![0f64; N], vec![0f64; N]);
    let mut spec = vec![[vec![0f32; 2 * B], vec![0f32; 2 * B]]; T + 3]; // (3 before it: their sound overlaps this part's start)
    for (i, s) in spec.iter_mut().enumerate() {
        let [a, b] = s;
        frame(fft, &mut re, &mut im, l, r, f0 - 3 + i as i64, a, b);
    }
    let mut x = vec![0f32; 2 * T * F];
    for c in 0..2 {
        for t in 0..T {
            let (s, o) = (&spec[t + 3][c], (c * T + t) * F);
            for k in 0..F {
                x[o + k] = s[2 * k].hypot(s[2 * k + 1]);
            }
        }
    }
    let t = std::time::Instant::now();
    let (v, a) = (ml::infer(&nets[0], &x)?, ml::infer(&nets[1], &x)?);
    let ms = t.elapsed().as_secs_f64() * 1000.; // (the nets' own time: the processor's, against the graphics card's)
    let mut out = [[vec![0f32; SEG], vec![0f32; SEG]], [vec![0f32; SEG], vec![0f32; SEG]]];
    let mut ma = vec![0f32; B];
    let start = f0 * HOP as i64; // (this part's sound: the padded song's samples from start)
    let g = 1. / (N as f64 * 1.5); // (Hann at a quarter's hop: its squares sum to 1.5)
    for i in 0..T + 3 {
        let (t, f_at) = (i.saturating_sub(3), (f0 - 3 + i as i64) * HOP as i64);
        for (stem, o2) in out.iter_mut().enumerate() {
            re.fill(0.);
            im.fill(0.);
            for c in 0..2 {
                let o = (c * T + t) * F;
                let mut top = 0f32;
                for k in 0..F {
                    let (vv, aa) = (v[o + k] * v[o + k], a[o + k] * a[o + k]);
                    let sum = vv + aa + EPS;
                    ma[k] = if stem == 1 { (vv + EPS / 2.) / sum } else { (aa + EPS / 2.) / sum };
                    if k >= F - 124 {
                        top += ma[k];
                    }
                }
                let ext = top / 124.;
                for m in ma.iter_mut().skip(F) {
                    *m = ext;
                }
                // (each side into its own half of one inverse FFT: left real, right imaginary)
                let s = &spec[i][c];
                for k in 0..B {
                    let (xr, xi) = ((s[2 * k] * ma[k]) as f64, (s[2 * k + 1] * ma[k]) as f64);
                    if c == 0 {
                        re[k] += xr;
                        im[k] += xi;
                        if k > 0 && k < B - 1 {
                            re[N - k] += xr;
                            im[N - k] -= xi;
                        }
                    } else {
                        re[k] -= xi;
                        im[k] += xr;
                        if k > 0 && k < B - 1 {
                            re[N - k] += xi;
                            im[N - k] += xr;
                        }
                    }
                }
            }
            fft.run(&mut re, &mut im, true);
            let [ol, or] = o2;
            for n in 0..N {
                let j = f_at + n as i64 - start;
                if j >= 0 && (j as usize) < SEG {
                    ol[j as usize] += (re[n] * fft.win[n] * g) as f32;
                    or[j as usize] += (im[n] * fft.win[n] * g) as f32;
                }
            }
        }
    }
    let [[al, ar], [vl, vr]] = out;
    let voice = vl.iter().zip(&vr).map(|(a, b)| (a + b) / 2.).collect();
    Ok((al, ar, voice, ms, x, vec![v, a]))
}

// a part by SCNet, a piece at a time: each the song from CTX before it to CTX after (silence past the song's ends), its
// spectra as SCNet's own STFT makes them (a plain window, 1/64, the chunk's ends reflected), the net's voice back to
// sound — the middle kept; the music: the song less the voice. (fresh: Windows' processor — its session made afresh
// between the pieces, as between parts: see run.) What the first piece heard and said, and its time: the graphics
// card's check. (slow: given up, nothing made, where even the quicker of its first two pieces took the net longer than
// that — a moment's hold-up of one piece doesn't count; see run)
fn part_scnet(fft: &Fft, n: &mut Net, fresh: bool, l: &[f32], r: &[f32], p: i64, slow: f64) -> ml::Result<Option<Part>> {
    let p0 = p * SEG as i64 - N as i64; // (the part's first sample, in the song: the parts' own grid)
    let len = (SL + SPAD) as i64;
    let g = 1. / (N as f64).sqrt();
    let (mut re, mut im) = (vec![0f64; N], vec![0f64; N]);
    let (mut vl, mut vr) = (vec![0f32; SEG], vec![0f32; SEG]);
    let mut first = None;
    let mut best = f64::INFINITY;
    for h in 0..SEG / PIECE {
        let s0 = p0 + (h * PIECE) as i64 - CTX as i64; // (the chunk's first sample, in the song)
        let at = |c: &[f32], j: i64| {
            let j = if j < 0 { -j } else if j >= len { 2 * (len - 1) - j } else { j };
            let s = s0 + j;
            if j < SL as i64 && s >= 0 && (s as usize) < c.len() { c[s as usize] as f64 } else { 0. }
        };
        let mut x = vec![0f32; 4 * B * ST]; // ([1, 4, B, ST]: the left's re and im, the right's)
        for t in 0..ST {
            let f_at = (t * HOP) as i64 - (N / 2) as i64;
            for i in 0..N {
                re[i] = at(l, f_at + i as i64);
                im[i] = at(r, f_at + i as i64);
            }
            fft.run(&mut re, &mut im, false);
            for k in 0..B {
                let j = (N - k) % N;
                for (ch, v) in [(re[k] + re[j]) / 2., (im[k] - im[j]) / 2., (im[k] + im[j]) / 2., (re[j] - re[k]) / 2.].into_iter().enumerate() {
                    x[(ch * B + k) * ST + t] = (v * g) as f32;
                }
            }
        }
        if h > 0 && fresh {
            ml::rest(n);
            ml::wake(n);
        }
        let tm = std::time::Instant::now();
        let y = ml::infer(n, &x)?;
        let ms = tm.elapsed().as_secs_f64() * 1000.;
        best = best.min(ms);
        if h == 1 && best > slow {
            return Ok(None);
        }
        // back to sound: each frame's voice, left and right in one inverse FFT (their lowest and highest bins' imaginary
        // parts not heard, as in SCNet's own), 1/64 again; on every kept sample, 4 frames overlap
        for t in 0..ST {
            let f_at = (t * HOP) as i64 - (N / 2) as i64 - CTX as i64; // (where the frame starts, from the kept middle's start)
            if f_at + N as i64 <= 0 || f_at >= PIECE as i64 {
                continue;
            }
            for k in 0..B {
                let o = |ch: usize| y[(ch * B + k) * ST + t] as f64;
                let edge = k == 0 || k == B - 1;
                let (lr, li, rr, ri) = (o(0), if edge { 0. } else { o(1) }, o(2), if edge { 0. } else { o(3) });
                (re[k], im[k]) = (lr - ri, li + rr); // (left + j right)
                if !edge {
                    (re[N - k], im[N - k]) = (lr + ri, rr - li); // (and their mirror: conjugates)
                }
            }
            fft.run(&mut re, &mut im, true);
            for i in 0..N {
                let j = f_at + i as i64;
                if j >= 0 && (j as usize) < PIECE {
                    vl[h * PIECE + j as usize] += (re[i] * g / 4.) as f32;
                    vr[h * PIECE + j as usize] += (im[i] * g / 4.) as f32;
                }
            }
        }
        first.get_or_insert((ms, x, y));
    }
    let mix = |c: &[f32], i: usize| {
        let s = p0 + i as i64;
        if s >= 0 { c.get(s as usize).copied().unwrap_or(0.) } else { 0. }
    };
    let al = (0..SEG).map(|i| mix(l, i) - vl[i]).collect();
    let ar = (0..SEG).map(|i| mix(r, i) - vr[i]).collect();
    let voice = vl.iter().zip(&vr).map(|(a, b)| (a + b) / 2.).collect();
    let (ms, x, y) = first.unwrap_or_default();
    Ok(Some((al, ar, voice, ms, x, vec![y])))
}

// Spleeter's two nets: the voice's and the music's
fn spleeter(v: &str, a: &str) -> ml::Result<Vec<Net>> {
    let sp = [2, 1, T as i64, F as i64];
    Ok(vec![ml::net(v, &sp)?, ml::net(a, &sp)?])
}

// where a part made goes — its number, its start (s), its music (left, right) and voice in 16-bit's units at 44.1 kHz —
// and what the page's "ai-part" says with it
type Put<'a> = &'a dyn Fn(i64, f64, &[[f32; 2]], &[f32]) -> serde_json::Value;

// Sing's AI, as the engine starts it. On computers a program of its own — this one again, "--ai" (child, below): started
// with Sing's AI, ended when Sing's turned off, and with it all it held — the graphics card's driver's share too, ~0.2 GB
// that stayed loaded in the engine once used — the engine passing the page's asks on and keeping the parts it makes. On
// Android: inside the engine.
pub fn start(sh: Arc<crate::Shared>, tx: mpsc::Sender<String>) -> mpsc::Sender<Job> {
    let (s, r) = mpsc::channel::<Job>();
    #[cfg(target_os = "android")]
    std::thread::spawn(move || {
        ml::init();
        let put = |p: i64, start: f64, acc: &[[f32; 2]], voice: &[f32]| {
            crate::put_ai(&sh, p, start, acc, voice);
            json!({})
        };
        run(&tx, &r, &put, true); // (the nets' files: the app's to keep — SoundPlugin hands them over again each time Sing's turned on, and deletes them)
    });
    #[cfg(not(target_os = "android"))]
    std::thread::spawn(move || proxy(sh, tx, r));
    s
}

// The AI program (the engine's "--ai"): the engine's asks in on stdin ("ai-model"; "ai-song"; "ai-stop": that song's work
// dropped), what happens out on stdout; each part a file of its own (16-bit: its music's left, right, then its voice —
// the page's parts' own form), the engine reading it, and deleting it. The engine gone: this too.
#[cfg(not(target_os = "android"))]
pub fn child() {
    use std::io::{BufRead, Write};
    let (jobs, rx) = mpsc::channel::<Job>();
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines().map_while(Result::ok) {
            let Ok(v) = serde_json::from_str::<serde_json::Value>(&line) else { continue };
            let s = |k: &str| v[k].as_str().unwrap_or("").to_string();
            let _ = jobs.send(match v["op"].as_str().unwrap_or("") {
                "ai-model" => Job::Model(s("scnet"), s("vocals"), s("acc")),
                "ai-song" => Job::Song { song: v["song"].clone(), url: s("url"), from: v["from"].as_i64().unwrap_or(0) },
                _ => Job::Stop,
            });
        }
        std::process::exit(0);
    });
    let (tx, out) = mpsc::channel::<String>();
    std::thread::spawn(move || {
        let mut o = std::io::stdout().lock();
        for l in out {
            let _ = writeln!(o, "{l}").and_then(|_| o.flush());
        }
    });
    ml::init();
    let n = std::sync::atomic::AtomicU64::new(0);
    let put = |_: i64, start: f64, acc: &[[f32; 2]], voice: &[f32]| {
        let f = std::env::temp_dir().join(format!("netherflow-sound-x{}{:05}.bin", std::process::id(), n.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
        let q = |x: f32| (x.round().clamp(-32767., 32767.) as i16).to_le_bytes();
        let b: Vec<u8> = acc.iter().map(|s| s[0]).chain(acc.iter().map(|s| s[1])).chain(voice.iter().copied()).flat_map(q).collect();
        match std::fs::write(&f, b) {
            Ok(()) => json!({ "file": f.to_string_lossy(), "start": start }),
            Err(_) => json!({}),
        }
    };
    run(&tx, &rx, &put, true);
}

// the AI program, running
#[cfg(not(target_os = "android"))]
struct Child {
    p: std::process::Child,
    stdin: std::process::ChildStdin,
    ending: Arc<std::sync::atomic::AtomicBool>,
}

#[cfg(not(target_os = "android"))]
impl Child {
    // started, given the nets; its lines read: a part's file into the engine's parts (as the page's own are) and the
    // page told; the rest passed on as they are. (down: one found this computer too slow for SCNet — see run — and
    // the next started isn't given it: found out once, for as long as the engine runs)
    fn start(sh: &Arc<crate::Shared>, tx: &mpsc::Sender<String>, model: &serde_json::Value, down: &Arc<std::sync::atomic::AtomicBool>) -> Option<Child> {
        use std::io::BufRead;
        use std::process::{Command, Stdio};
        let mut p = Command::new(std::env::current_exe().ok()?).arg("--ai").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
        let (stdin, stdout) = (p.stdin.take()?, p.stdout.take()?);
        let ending = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let (sh, tx, end, dn) = (sh.clone(), tx.clone(), ending.clone(), down.clone());
        std::thread::spawn(move || {
            for l in std::io::BufReader::new(stdout).lines().map_while(Result::ok) {
                let Ok(mut v) = serde_json::from_str::<serde_json::Value>(&l) else { continue };
                if v["down"] == true {
                    dn.store(true, std::sync::atomic::Ordering::Relaxed);
                }
                if v["ev"] == "ai-part" {
                    let f = v["file"].as_str().unwrap_or("").to_string();
                    if !f.is_empty() && crate::load_ai(sh.clone(), v["p"].as_i64().unwrap_or(0), f, v["start"].as_f64().unwrap_or(0.)) {
                        if let Some(o) = v.as_object_mut() {
                            o.remove("file");
                            o.remove("start");
                        }
                    } else {
                        v = json!({ "ev": "ai-error", "song": v["song"], "msg": "a part not handed over" });
                    }
                }
                let _ = tx.send(v.to_string());
            }
            if !end.load(std::sync::atomic::Ordering::Relaxed) {
                let _ = tx.send(json!({ "ev": "ai-error", "msg": "the AI stopped" }).to_string());
            }
        });
        let mut c = Child { p, stdin, ending };
        let mut m = model.clone();
        if down.load(std::sync::atomic::Ordering::Relaxed) {
            m["scnet"] = json!("");
        }
        c.send(&m).then_some(c)
    }
    fn send(&mut self, v: &serde_json::Value) -> bool {
        use std::io::Write;
        writeln!(self.stdin, "{v}").and_then(|_| self.stdin.flush()).is_ok()
    }
    fn end(mut self) {
        self.ending.store(true, std::sync::atomic::Ordering::Relaxed);
        let _ = self.p.kill();
        let _ = self.p.wait();
    }
}

// The engine's side: the page's asks passed on — the AI program started with the nets (the page's copies, kept for its
// next start; let go when others come, and at the end), started again when Sing's next on, ended when it's turned off
#[cfg(not(target_os = "android"))]
fn proxy(sh: Arc<crate::Shared>, tx: mpsc::Sender<String>, rx: mpsc::Receiver<Job>) {
    let (mut model, mut ai): (Option<serde_json::Value>, Option<Child>) = (None, None);
    let down = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let let_go = |m: &serde_json::Value| {
        for k in ["scnet", "vocals", "acc"] {
            if let Some(f) = m[k].as_str().filter(|f| !f.is_empty()) {
                let _ = std::fs::remove_file(f);
            }
        }
    };
    for job in rx.iter() {
        let line = match job {
            Job::Model(s, v, a) => {
                if let Some(c) = ai.take() {
                    c.end();
                }
                if let Some(old) = model.take() {
                    let_go(&old);
                }
                let m = json!({ "op": "ai-model", "scnet": s, "vocals": v, "acc": a });
                ai = Child::start(&sh, &tx, &m, &down);
                model = Some(m);
                continue;
            }
            Job::Sleep => {
                if let Some(c) = ai.take() {
                    c.end();
                }
                continue;
            }
            Job::Stop => json!({ "op": "ai-stop" }),
            Job::Song { song, url, from } => json!({ "op": "ai-song", "song": song, "url": url, "from": from }),
        };
        if ai.as_mut().is_some_and(|c| c.send(&line)) || line["op"] == "ai-stop" {
            continue;
        }
        if let Some(c) = ai.take() {
            c.end();
        }
        ai = model.as_ref().and_then(|m| Child::start(&sh, &tx, m, &down)); // (not running — Sing was turned off — or gone)
        if let Some(c) = ai.as_mut() {
            c.send(&line);
        }
    }
    if let Some(c) = ai.take() {
        c.end();
    }
    if let Some(m) = model {
        let_go(&m);
    }
}

struct Cur {
    song: serde_json::Value,
    l: Vec<f32>,
    r: Vec<f32>,
    done: Vec<bool>,
    from: usize,
}

// the AI at work: its nets, the song, the parts made one by one (put); keep: the nets' files left for their owner (the
// engine, starting this again) — else let go once read
fn run(tx: &mpsc::Sender<String>, rx: &mpsc::Receiver<Job>, put: Put, keep: bool) {
    let fft = Fft::new();
    let (mut nets, mut cur): (Option<Vec<Net>>, Option<Cur>) = (None, None);
    let mut spare: Option<(String, String)> = None; // (Spleeter's files, to go back to where SCNet's too slow: below)
    let mut passed = false; // (SCNet's made a part quickly enough here)
    let mut pending: Vec<Job> = Vec::new();
    let cpu_only = !ml::GPU || std::env::var_os("NETHERFLOW_AI_CPU").is_some(); // (NETHERFLOW_AI_CPU: the checks' comparison)
    let mut gpu_tried = cpu_only;
    let mut gpu_on = false; // (the nets on the graphics card now)
    let say = |v: serde_json::Value| {
        let _ = tx.send(v.to_string());
    };
    loop {
        let busy = nets.is_some() && cur.as_ref().is_some_and(|c| c.done.iter().any(|d| !d));
        let next = if !pending.is_empty() {
            Some(pending.remove(0))
        } else if busy {
            rx.try_recv().ok()
        } else {
            match rx.recv() {
                Ok(j) => Some(j),
                Err(_) => return,
            }
        };
        match next {
            Some(Job::Model(s, v, a)) => {
                // SCNet's where it's handed over and the ML here takes it (an older Windows' may not know its ONNX),
                // else Spleeter's — its files remembered beside SCNet too, to go back to if SCNet's too slow here:
                // where they're kept (not the page's copies, let go once read) and there are any (a phone's handed
                // SCNet alone: watched with nothing to go back to, its first part was given up after two pieces and
                // made again, each time Sing's AI was turned on)
                let sc = (!s.is_empty()).then(|| ml::net(&s, &[1, 4, B as i64, ST as i64]));
                let both = !v.is_empty() && !a.is_empty();
                spare = (keep && both && matches!(sc, Some(Ok(_)))).then(|| (v.clone(), a.clone()));
                passed = false;
                let got = match sc {
                    Some(Ok(n)) => Ok(vec![n]),
                    sc => {
                        if let Some(Err(e)) = sc {
                            say(json!({ "ev": "ai-net", "net": "spleeter", "msg": format!("SCNet: {e}") }));
                        }
                        spleeter(&v, &a)
                    }
                };
                if !keep {
                    for f in [&s, &v, &a].into_iter().filter(|f| !f.is_empty()) {
                        let _ = std::fs::remove_file(f); // (the page's copies: read, gone)
                    }
                }
                match got {
                    Ok(g) => {
                        say(json!({ "ev": "ai-net", "net": if g.len() == 1 { "scnet" } else { "spleeter" } }));
                        nets = Some(g);
                        (gpu_tried, gpu_on) = (cpu_only, false);
                    }
                    Err(e) => say(json!({ "ev": "ai-error", "msg": format!("the AI's nets: {e}") })),
                }
            }
            Some(Job::Stop) => cur = None,
            // (Sing off, on a phone — a computer's AI program is ended instead: the nets let go too, ~0.1 GB, handed
            // over again when Sing's next on)
            Some(Job::Sleep) => (cur, nets) = (None, None),
            Some(Job::Song { song, url, from }) => {
                if cur.as_ref().is_some_and(|c| c.song == song) {
                    if let Some(c) = cur.as_mut() {
                        c.from = from.max(0) as usize; // (a seek: from there)
                    }
                } else {
                    cur = None;
                    // the song, decoded again here at 44.1 kHz (the page's own, as the model hears); stopped by what comes meanwhile
                    match decode(&url, &song, rx, &mut pending, &say) {
                        Some((l, r)) => {
                            let n = ((l.len() + N) as f64 / SEG as f64).ceil() as usize;
                            say(json!({ "ev": "ai-total", "song": song, "total": n }));
                            cur = Some(Cur { song, l, r, done: vec![false; n], from: (from.max(0) as usize).min(n.saturating_sub(1)) });
                        }
                        None => {}
                    }
                }
            }
            None => {}
        }
        // (all that's asked, before the next part: a part's a long while in the making on a slow machine, and the page
        // asks for the part it plays twice a second — one ask taken between two parts, Sing off or another song waited
        // behind them all, the song before's parts made to the last first, and put where the next song's go)
        if !pending.is_empty() {
            continue;
        }
        if let Ok(j) = rx.try_recv() {
            pending.push(j);
            continue;
        }
        // the next part: from where it plays, on to the end, then the start
        let (Some(now), Some(c)) = (nets.as_mut(), cur.as_mut()) else { continue };
        let n = c.done.len();
        let Some(p) = (0..n).map(|i| (c.from + i) % n).find(|&i| !c.done[i]) else { continue };
        let mut onto = None;
        // (SCNet on Windows' processor: its session let go after each piece, its memory given back at once — before the
        // graphics card's tried, too — and made afresh: a session's second run sets aside the plan its first made, as
        // much again, on top of what the first took and kept; a fresh one only ever takes the first's, for its second.
        // ONNX Runtime's own keeps nothing between runs: nothing to do)
        let fresh = now.len() == 1 && !gpu_on;
        // SCNet watched, once it's settled where it runs (the graphics card tried, where there is one): a part too
        // slow (SLOW), or not run at all — Spleeter's from here on, that part too. Its first part there: said with
        // "down" (the computer's too slow for it: the engine doesn't hand it SCNet again); after parts made in time
        // (the computer busy, or hot and slowed): till the AI's next started — Sing off and on
        let watch = now.len() == 1 && gpu_tried && spare.is_some();
        let made = if now.len() == 1 {
            part_scnet(&fft, &mut now[0], fresh, &c.l, &c.r, p as i64, if watch { SLOW } else { f64::INFINITY })
        } else {
            part(&fft, now, &c.l, &c.r, p as i64).map(Some)
        };
        if fresh {
            ml::rest(&now[0]);
        }
        let back = match (&made, &spare) {
            (Ok(None) | Err(_), Some((v, a))) if watch => spleeter(v, a).ok(),
            _ => None,
        };
        if let Some(sp) = back {
            let why = made.err().map_or("too slow here".to_string(), |e| e.to_string());
            say(json!({ "ev": "ai-net", "net": "spleeter", "down": !passed, "msg": format!("SCNet: {why}") }));
            (nets, spare, gpu_on) = (Some(sp), None, false);
            continue;
        }
        match made {
            Ok(None) => spare = None, // (given up, and Spleeter's not there to go back to: SCNet's it is, unwatched)
            Ok(Some((al, ar, v, ms, x, y))) => {
                c.done[p] = true;
                passed |= watch;
                if let Some(d) = std::env::var_os("NETHERFLOW_AI_DUMP") {
                    // (the checks': each part as made — the music's left, its right, the voice — to set beside the model's own)
                    let b: Vec<u8> = al.iter().chain(&ar).chain(&v).flat_map(|s| s.to_le_bytes()).collect();
                    let _ = std::fs::write(std::path::Path::new(&d).join(format!("{p}.f32")), b);
                }
                let acc: Vec<[f32; 2]> = al.iter().zip(&ar).map(|(a, b)| [a * 32767., b * 32767.]).collect();
                let voice: Vec<f32> = v.iter().map(|x| x * 32767.).collect();
                // (stopped while it was made — Sing off, another song: not kept. Put after its song's parts were let
                // go, it stood among the next song's, and was heard there where that had none of its own yet)
                while let Ok(j) = rx.try_recv() {
                    pending.push(j);
                }
                if !pending.iter().any(|j| matches!(j, Job::Stop | Job::Sleep) || matches!(j, Job::Song { song, .. } if *song != c.song)) {
                    let mut said = json!({ "ev": "ai-part", "song": c.song, "p": p });
                    if let (Some(s), serde_json::Value::Object(more)) = (said.as_object_mut(), put(p as i64, (p as f64 * SEG as f64 - N as f64) / crate::AI_SR, &acc, &voice)) {
                        s.extend(more);
                    }
                    say(said);
                }
                if c.done.iter().all(|d| *d) {
                    say(json!({ "ev": "ai-done", "song": c.song }));
                    (c.l, c.r) = (Vec::new(), Vec::new()); // (the song's own sound let go, every part made: ~85 MB a 4-minute song)
                }
                // (the first part made on the processor — the AI on as quickly as ever — then the graphics card tried, once:
                // kept where it's as good and quicker, and the rest made there)
                if !gpu_tried {
                    gpu_tried = true;
                    let t = std::time::Instant::now();
                    match gpu(now, &x, &y) {
                        Ok((g, gms, mean, max)) if gms < ms * 0.8 && mean < 0.01 => {
                            say(json!({ "ev": "ai-gpu", "on": true, "ms": ms.round(), "gpu": gms.round(), "mean": mean, "max": max, "ready": t.elapsed().as_millis() as u64 }));
                            onto = Some(g);
                        }
                        Ok((_, gms, mean, max)) => say(json!({ "ev": "ai-gpu", "on": false, "ms": ms.round(), "gpu": gms.round(), "mean": mean, "max": max })),
                        Err(e) => say(json!({ "ev": "ai-gpu", "on": false, "msg": e.to_string() })),
                    }
                }
            }
            Err(e) => {
                say(json!({ "ev": "ai-error", "song": c.song, "msg": e.to_string() }));
                cur = None;
            }
        }
        if let Some(g) = onto {
            nets = Some(g); // (the processor's sessions let go)
            gpu_on = true;
        } else if let Some(n) = nets.as_mut().and_then(|n| n.first_mut()).filter(|_| fresh) {
            ml::wake(n);
        }
    }
}

fn decode(url: &str, song: &serde_json::Value, rx: &mpsc::Receiver<Job>, pending: &mut Vec<Job>, say: &dyn Fn(serde_json::Value)) -> Option<(Vec<f32>, Vec<f32>)> {
    let mut s = match crate::mf::Source::open(url, crate::AI_SR as u32) {
        Ok(s) => s,
        Err(e) => {
            say(json!({ "ev": "ai-error", "song": song, "msg": e }));
            return None;
        }
    };
    let (mut l, mut r) = (Vec::new(), Vec::new());
    let mut told = 0f64;
    loop {
        // (asked meanwhile: kept for after; stopped, or another song: this one dropped)
        while let Ok(j) = rx.try_recv() {
            let stop = matches!(&j, Job::Stop | Job::Sleep) || matches!(&j, Job::Song { song: s2, .. } if s2 != song); // (Sleep: Sing off, on a phone)
            pending.push(j);
            if stop {
                return None;
            }
        }
        match s.read() {
            Ok(Some(fr)) => {
                for x in fr {
                    l.push(x[0]);
                    r.push(x[1]);
                }
                let f = if s.dur > 0. { l.len() as f64 / crate::AI_SR / s.dur } else { 0. };
                if f - told > 0.05 {
                    told = f;
                    say(json!({ "ev": "ai-got", "song": song, "f": f.min(1.) }));
                }
            }
            Ok(None) => return (!l.is_empty()).then_some((l, r)),
            Err(e) => {
                say(json!({ "ev": "ai-error", "song": song, "msg": e }));
                return None;
            }
        }
    }
}

/// The voice alone of a whole song, by Spleeter's two nets (`v`, `a`: the AI karaoke pack's) on the processor — for the
/// lyrics' timing (the app's lyrics/words.rs: where the voice comes in, under a heavy beat the whole mix hides). The song
/// at 44.1 kHz (its left, its right; -1 to 1), the voice back as long as it, in step with it. ~70 ms a part (11.9 s).
/// Err: the nets wouldn't load or run, or `stop` said so between parts.
pub fn voice_alone(v: &str, a: &str, l: &[f32], r: &[f32], stop: &dyn Fn() -> bool) -> Result<Vec<f32>, String> {
    ml::init();
    let nets = spleeter(v, a).map_err(|e| format!("{e:?}"))?;
    let fft = Fft::new();
    // (part p's sound starts N before p's own start: see part; one more part for the song's last N)
    let mut out = Vec::with_capacity(l.len() + SEG);
    for p in 0..(l.len() + N).div_ceil(SEG) {
        if stop() {
            return Err("stopped".into());
        }
        out.extend(part(&fft, &nets, l, r, p as i64).map_err(|e| format!("{e:?}"))?.2);
    }
    Ok(out.into_iter().skip(N).take(l.len()).collect())
}
