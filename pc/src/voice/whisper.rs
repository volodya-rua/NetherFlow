// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// The voice pack's recognizer (the desktop helper's whisper.rs, moved in — it was the page's worker, whisper.js, line for
// line): OpenAI's Whisper (base.en, made ONNX by Hugging Face's onnx-community) run by Windows' own ML on this computer —
// what's said never leaves it. Its files read from the pack's folder once, on a thread of its own, then one sentence at a
// time: its words back. The thread ends, and its memory's let go, when nobody holds it any more. Between sentences, a
// song's plain lyrics timed by it (lyrics/listen.rs): told the lines, asked only where each starts.
// ponytail: the English pack alone (the page also had an older multilingual one) — its language step when one's offered
use super::Job;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use windows::core::{Interface, HSTRING};
use windows::AI::MachineLearning::*;

const SR: usize = 16000;
const NFFT: usize = 400;
const HOP: usize = 160;
const MELS: usize = 80;
const FRAMES: usize = 3000;
const BINS: usize = NFFT / 2 + 1;
const HEADS: i64 = 8; // (Whisper base's attention: 8 heads of 64)
const HEAD: i64 = 64;

/// Whisper, loaded from the pack's folder on a thread of its own: what it's asked, answered in turn — and between, a
/// song's lyrics being timed, a window at a time (voice control never waits for all of it).
pub fn start(dir: PathBuf) -> mpsc::Sender<Job> {
    let (tx, rx) = mpsc::channel::<Job>();
    std::thread::spawn(move || {
        unsafe {
            let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
        }
        let mel = Mel::new();
        let w = Whisper::load(&dir);
        let mut timing: Option<Timing> = None;
        loop {
            let job = match timing.as_mut() {
                // (nothing asked: the lyrics' next window — to their end, even once nobody else holds Whisper)
                Some(j) => match rx.try_recv() {
                    Ok(job) => job,
                    Err(_) => {
                        if let Some(r) = w.as_ref().map_or_else(|e| Some(Err(e.clone())), |w| w.time_step(&mel, j)) {
                            let _ = j.reply.send(r);
                            timing = None;
                        }
                        continue;
                    }
                },
                None => match rx.recv() {
                    Ok(job) => job,
                    Err(_) => return,
                },
            };
            match job {
                Job::Ask { pcm, names, wake, reply } => {
                    let _ = reply.send(match &w {
                        Ok(w) => w.hear(&mel, &pcm, &names, wake),
                        Err(e) => Err(e.clone()),
                    });
                }
                // (a newer song's: in the other's place)
                Job::Lyrics { pcm, lines, reply } => timing = Some(Timing { pcm, at: vec![None; lines.len()], lines, seek: 0., next: 0, sure: 0, reply }),
            }
        }
    });
    tx
}

// a song's lyrics being timed (lyrics/listen.rs): how far into the song it's got, each line's start once placed, the
// next line to place, how many it placed fairly surely
struct Timing {
    pcm: Vec<f32>,
    lines: Vec<String>,
    seek: f32,
    at: Vec<Option<f32>>,
    next: usize,
    sure: usize,
    reply: mpsc::Sender<Result<(Vec<Option<f32>>, usize), String>>,
}

// ---- the log-mel spectrogram, as Whisper's own feature extractor makes it: 30 s (the rest silence), a periodic Hann
// window of 400, hop 160, reflect-padded at the ends; 80 mel bands (Slaney's scale and areas, as librosa makes them);
// log10, the quietest held at 8 below the loudest, then (x + 4) / 4
struct Mel {
    hann: Vec<f64>,
    cos: Vec<f64>,
    sin: Vec<f64>,
    filt: Vec<f64>,
}

impl Mel {
    fn new() -> Self {
        use std::f64::consts::PI;
        let hann = (0..NFFT).map(|i| 0.5 - 0.5 * (2. * PI * i as f64 / NFFT as f64).cos()).collect();
        let (mut cos, mut sin) = (vec![0.; BINS * NFFT], vec![0.; BINS * NFFT]);
        for k in 0..BINS {
            for n in 0..NFFT {
                let a = 2. * PI * (k * n) as f64 / NFFT as f64;
                cos[k * NFFT + n] = a.cos();
                sin[k * NFFT + n] = a.sin();
            }
        }
        let (f_sp, min_log_hz) = (200. / 3., 1000.);
        let (min_log_mel, step) = (min_log_hz / f_sp, (6.4f64).ln() / 27.);
        let to_mel = |hz: f64| if hz >= min_log_hz { min_log_mel + (hz / min_log_hz).ln() / step } else { hz / f_sp };
        let to_hz = |m: f64| if m >= min_log_mel { min_log_hz * (step * (m - min_log_mel)).exp() } else { f_sp * m };
        let top = to_mel(SR as f64 / 2.);
        let pts: Vec<f64> = (0..MELS + 2).map(|i| to_hz(top * i as f64 / (MELS + 1) as f64)).collect();
        let mut filt = vec![0.; MELS * BINS];
        for m in 0..MELS {
            let (lo, mid, hi) = (pts[m], pts[m + 1], pts[m + 2]);
            let norm = 2. / (hi - lo);
            for k in 0..BINS {
                let f = (k * SR) as f64 / NFFT as f64;
                filt[m * BINS + k] = ((f - lo) / (mid - lo)).min((hi - f) / (hi - mid)).max(0.) * norm;
            }
        }
        Mel { hann, cos, sin, filt }
    }

    fn run(&self, pcm: &[f32]) -> Vec<f32> {
        let n = pcm.len().min(SR * 30);
        // (centred frames: the sound reflect-padded by half a window at its start; its end padded with silence, as
        // Whisper's pads the 30 s, then reflected)
        let mut x = vec![0f32; SR * 30];
        x[..n].copy_from_slice(&pcm[..n]);
        let mut padded = vec![0f32; SR * 30 + NFFT];
        for i in 0..NFFT / 2 {
            padded[i] = x[NFFT / 2 - i];
        }
        padded[NFFT / 2..NFFT / 2 + x.len()].copy_from_slice(&x);
        for i in 0..NFFT / 2 {
            padded[NFFT / 2 + x.len() + i] = x[x.len() - 2 - i];
        }
        let mut out = vec![0f32; MELS * FRAMES];
        let (mut power, mut frame) = (vec![0f64; BINS], vec![0f64; NFFT]);
        let live = FRAMES.min(n.div_ceil(HOP) + 2); // (frames past the sound are silence: log10(1e-10) each)
        let mut max = f32::NEG_INFINITY;
        for t in 0..FRAMES {
            if t < live {
                for i in 0..NFFT {
                    frame[i] = padded[t * HOP + i] as f64 * self.hann[i];
                }
                for k in 0..BINS {
                    let (c, s) = (&self.cos[k * NFFT..(k + 1) * NFFT], &self.sin[k * NFFT..(k + 1) * NFFT]);
                    let (mut re, mut im) = (0., 0.);
                    for i in 0..NFFT {
                        re += frame[i] * c[i];
                        im -= frame[i] * s[i];
                    }
                    power[k] = re * re + im * im;
                }
            }
            for m in 0..MELS {
                let v = if t < live {
                    let f = &self.filt[m * BINS..(m + 1) * BINS];
                    (f.iter().zip(&power).map(|(a, b)| a * b).sum::<f64>().max(1e-10)).log10() as f32
                } else {
                    -10.
                };
                out[m * FRAMES + t] = v;
                max = max.max(v);
            }
        }
        for v in out.iter_mut() {
            *v = (v.max(max - 8.) + 4.) / 4.;
        }
        out
    }
}

// ---- its words back from its tokens, and words to tokens (byte-level BPE, as GPT-2's: each token's characters stand
// for bytes)
struct Tok {
    vocab: HashMap<String, u32>,
    by_id: HashMap<u32, String>,
    rank: HashMap<String, usize>,
    byte: HashMap<char, u8>,
    chr: Vec<char>,
}

impl Tok {
    fn new(vocab: &str, merges: &str) -> Result<Self, String> {
        let v: HashMap<String, u32> = serde_json::from_str::<HashMap<String, u64>>(vocab).map_err(|e| format!("vocab: {e}"))?.into_iter().map(|(k, i)| (k, i as u32)).collect();
        let by_id = v.iter().map(|(k, &i)| (i, k.clone())).collect();
        let rank = merges.split('\n').skip(1).map(|l| l.trim_end_matches('\r')).filter(|l| !l.is_empty()).enumerate().map(|(i, m)| (m.to_string(), i)).collect();
        let mut bs: Vec<u32> = (33..=126).chain(161..=172).chain(174..=255).collect();
        let mut cs = bs.clone();
        let mut k = 0;
        for b in 0..256 {
            if !bs.contains(&b) {
                bs.push(b);
                cs.push(256 + k);
                k += 1;
            }
        }
        let mut chr = vec!['\0'; 256];
        let mut byte = HashMap::new();
        for (b, c) in bs.iter().zip(&cs) {
            let c = char::from_u32(*c).unwrap_or('\0');
            chr[*b as usize] = c;
            byte.insert(c, *b as u8);
        }
        Ok(Tok { vocab: v, by_id, rank, byte, chr })
    }

    fn decode(&self, ids: &[u32], eot: u32) -> String {
        let mut bytes = Vec::new();
        for id in ids {
            if *id >= eot {
                continue;
            }
            if let Some(t) = self.by_id.get(id) {
                bytes.extend(t.chars().filter_map(|c| self.byte.get(&c)));
            }
        }
        String::from_utf8_lossy(&bytes).trim().to_string()
    }

    fn encode(&self, text: &str) -> Vec<u32> {
        let mut out = Vec::new();
        for piece in pieces(text) {
            let mut w: Vec<String> = piece.bytes().map(|b| self.chr[b as usize].to_string()).collect();
            loop {
                // (the best-ranked pair joined, again and again)
                let mut at = None;
                let mut best = usize::MAX;
                for i in 0..w.len().saturating_sub(1) {
                    if let Some(&r) = self.rank.get(&format!("{} {}", w[i], w[i + 1])) {
                        if r < best {
                            (best, at) = (r, Some(i));
                        }
                    }
                }
                let Some(i) = at else { break };
                let j = w.remove(i + 1);
                w[i].push_str(&j);
            }
            out.extend(w.iter().filter_map(|t| self.vocab.get(t)));
        }
        out
    }
}

// GPT-2's pieces: 's|'t|'re|'ve|'m|'ll|'d| ?\p{L}+| ?\p{N}+| ?[^\s\p{L}\p{N}]+|\s+(?!\S)|\s+
fn pieces(text: &str) -> Vec<String> {
    let c: Vec<char> = text.chars().collect();
    let (mut i, mut out) = (0, Vec::new());
    let run = |from: usize, f: &dyn Fn(char) -> bool| (from..c.len()).find(|&k| !f(c[k])).unwrap_or(c.len());
    let other = |x: char| !x.is_whitespace() && !x.is_alphabetic() && !x.is_numeric();
    while i < c.len() {
        let rest: String = c[i..c.len().min(i + 3)].iter().collect();
        if let Some(t) = ["'s", "'t", "'re", "'ve", "'m", "'ll", "'d"].iter().find(|t| rest.starts_with(**t)) {
            out.push(t.to_string());
            i += t.chars().count();
            continue;
        }
        let j = if c[i] == ' ' && i + 1 < c.len() { i + 1 } else { i };
        let end = if c[j].is_alphabetic() {
            run(j, &|x: char| x.is_alphabetic())
        } else if c[j].is_numeric() {
            run(j, &|x: char| x.is_numeric())
        } else if other(c[j]) {
            run(j, &other)
        } else {
            // (spaces: all but the last before a word, which goes with the word)
            let e = run(i, &|x: char| x.is_whitespace());
            if e < c.len() && e - i > 1 { e - 1 } else { e }
        };
        out.push(c[i..end].iter().collect());
        i = end;
    }
    out
}

// ---- the nets: the encoder once a sentence, the decoder (the merged one, that keeps what it's worked out) word by word
struct Whisper {
    enc: LearningModelSession,
    enc_in: HSTRING,
    enc_out: HSTRING,
    dec: LearningModelSession,
    past_names: Vec<String>,
    tok: Tok,
    gen: Value,
    eot: u32,
}

fn msg(e: windows::core::Error) -> String {
    e.message()
}

// the decoder, token by token, what it's worked out kept from step to step
struct Steps<'a> {
    dec: &'a LearningModelSession,
    past_names: &'a [String],
    hidden: TensorFloat,
    none: TensorFloat,
    past: Option<HashMap<String, TensorFloat>>,
}

impl<'a> Steps<'a> {
    fn new(w: &'a Whisper, hidden: TensorFloat) -> Result<Self, String> {
        // (nothing worked out yet, at the first step: Windows' ML won't take an empty tensor, as the page's did — one of
        // nought, which the first step's branch of the net never reads)
        let none = TensorFloat::CreateFromShapeArrayAndDataArray(&[1, HEADS, 1, HEAD], &[0.; (HEADS * HEAD) as usize]).map_err(msg)?;
        Ok(Steps { dec: &w.dec, past_names: &w.past_names, hidden, none, past: None })
    }

    // the new tokens: its scores for what comes after the last
    fn step(&mut self, ids: &[u32]) -> Result<Vec<f32>, String> {
        let b = LearningModelBinding::CreateFromSession(self.dec).map_err(msg)?;
        let ids64: Vec<i64> = ids.iter().map(|&t| t as i64).collect();
        b.Bind(&HSTRING::from("input_ids"), &TensorInt64Bit::CreateFromShapeArrayAndDataArray(&[1, ids.len() as i64], &ids64).map_err(msg)?).map_err(msg)?;
        b.Bind(&HSTRING::from("encoder_hidden_states"), &self.hidden).map_err(msg)?;
        b.Bind(&HSTRING::from("use_cache_branch"), &TensorBoolean::CreateFromShapeArrayAndDataArray(&[1], &[self.past.is_some()]).map_err(msg)?).map_err(msg)?;
        for n in self.past_names {
            b.Bind(&HSTRING::from(n.as_str()), self.past.as_ref().and_then(|p| p.get(n)).unwrap_or(&self.none)).map_err(msg)?;
        }
        let outs = self.dec.Evaluate(&b, &HSTRING::new()).and_then(|r| r.Outputs()).map_err(msg)?;
        let logits = outs.Lookup(&HSTRING::from("logits")).and_then(|t| t.cast::<TensorFloat>()).map_err(msg)?;
        let vsz = logits.Shape().and_then(|d| d.GetAt(2)).map_err(msg)? as usize;
        let mut row = vec![0f32; vsz];
        logits.GetAsVectorView().and_then(|v| v.GetMany(((ids.len() - 1) * vsz) as u32, &mut row)).map_err(msg)?;
        let mut kept = HashMap::new();
        for n in self.past_names {
            // (the sound's own: worked out once, at the first step)
            let t = match self.past.as_ref().and_then(|p| p.get(n)).filter(|_| n.contains(".encoder.")) {
                Some(t) => t.clone(),
                None => outs.Lookup(&HSTRING::from(n.replace("past_key_values", "present"))).and_then(|t| t.cast::<TensorFloat>()).map_err(msg)?,
            };
            kept.insert(n.clone(), t);
        }
        self.past = Some(kept);
        Ok(row)
    }
}

impl Whisper {
    fn load(dir: &Path) -> Result<Self, String> {
        let text = |n: &str| std::fs::read_to_string(dir.join(n)).map_err(|e| format!("{n}: {e}"));
        let (vocab, merges, gen) = (text("vocab.json")?, text("merges.txt")?, text("generation_config.json")?);
        let net = |n: &str| LearningModel::LoadFromFilePath(&HSTRING::from(dir.join(n).as_path())).map_err(|e| format!("{n}: {}", e.message()));
        let (em, dm) = (net("encoder_model_quantized.onnx")?, net("decoder_model_merged_quantized.onnx")?);
        let cpu = LearningModelDevice::Create(LearningModelDeviceKind::Cpu).map_err(msg)?;
        let enc = LearningModelSession::CreateFromModelOnDevice(&em, &cpu).map_err(msg)?;
        let dec = LearningModelSession::CreateFromModelOnDevice(&dm, &cpu).map_err(msg)?;
        let enc_in = em.InputFeatures().and_then(|f| f.GetAt(0)?.Name()).map_err(msg)?;
        let enc_out = em.OutputFeatures().and_then(|f| f.GetAt(0)?.Name()).map_err(msg)?;
        let ins = dm.InputFeatures().map_err(msg)?;
        let past_names = (0..ins.Size().map_err(msg)?).filter_map(|i| ins.GetAt(i).ok()?.Name().ok()).map(|n| n.to_string()).filter(|n| n.starts_with("past_key_values")).collect();
        let gen: Value = serde_json::from_str(&gen).map_err(|e| format!("generation_config.json: {e}"))?;
        let eot = gen["eos_token_id"].as_u64().unwrap_or(50256) as u32;
        Ok(Whisper { enc, enc_in, enc_out, dec, past_names, tok: Tok::new(&vocab, &merges)?, gen, eot })
    }

    // the sound's features through the encoder: what the decoder listens to
    fn encode(&self, mel: &Mel, pcm: &[f32]) -> Result<TensorFloat, String> {
        let feats = mel.run(pcm);
        let b = LearningModelBinding::CreateFromSession(&self.enc).map_err(msg)?;
        b.Bind(&self.enc_in, &TensorFloat::CreateFromShapeArrayAndDataArray(&[1, MELS as i64, FRAMES as i64], &feats).map_err(msg)?).map_err(msg)?;
        self.enc.Evaluate(&b, &HSTRING::new()).and_then(|r| r.Outputs()?.Lookup(&self.enc_out)?.cast::<TensorFloat>()).map_err(msg)
    }

    // a song's lyrics being timed (the current app's time_step): the next window's lines placed — None, more to come —,
    // or, every line placed or the song heard to its end, where each starts and how many surely
    fn time_step(&self, mel: &Mel, j: &mut Timing) -> Option<Result<(Vec<Option<f32>>, usize), String>> {
        if j.next >= j.lines.len() || j.seek >= j.pcm.len() as f32 / SR as f32 - 0.5 {
            return Some(Ok((std::mem::take(&mut j.at), j.sure)));
        }
        // (from where the singing starts: Whisper has a window's first line start at the window's start, music before it
        // or not)
        match self.onset(mel, &j.pcm[(j.seek * SR as f32) as usize..]) {
            Ok(k) => j.seek += k,
            Err(e) => return Some(Err(e)),
        }
        let from = ((j.seek * SR as f32) as usize).min(j.pcm.len());
        let win = &j.pcm[from..(from + SR * 30).min(j.pcm.len())];
        match self.force(mel, win, &j.lines[j.next..]) {
            Ok((placed, on)) => {
                for (a, p) in placed {
                    j.at[j.next] = Some(j.seek + a);
                    j.sure += usize::from(p > 0.3);
                    j.next += 1;
                }
                j.seek += on;
                None
            }
            Err(e) => Some(Err(e)),
        }
    }

    // where singing starts, from the sound's start: by Whisper's own "no speech" likelihood on each 1.5 s, the first under
    // a half (looked for up to 15 s on; none, the start), less a little
    fn onset(&self, mel: &Mel, pcm: &[f32]) -> Result<f32, String> {
        let g = &self.gen;
        let (sot, ns) = (g["decoder_start_token_id"].as_u64().unwrap_or(50257) as u32, g["no_timestamps_token_id"].as_u64().unwrap_or(50362) as usize - 1);
        let step = SR * 3 / 2;
        for k in 0..10 {
            let a = k * step;
            if a + SR / 2 >= pcm.len() {
                break;
            }
            let l = Steps::new(self, self.encode(mel, &pcm[a..(a + step).min(pcm.len())])?)?.step(&[sot])?;
            let m = l.iter().copied().fold(f32::NEG_INFINITY, f32::max);
            let p = (l[ns] - m).exp() / l.iter().map(|v| (v - m).exp()).sum::<f32>();
            if p < 0.5 {
                return Ok((k as f32 * 1.5 - 0.3).max(0.));
            }
        }
        Ok(0.)
    }

    // up to 30 s of a song with its lyrics told to Whisper line by line, from `lines`' first: where it hears each start —
    // its likeliest timestamp from the last line's end on, its end the likeliest after (where the end of all is likelier
    // than any — nothing more sung here — or a start's in the window's last second, it stops there: the next window
    // starts after the last line placed). Each line's start, seconds into the window, and how sure — its share of the
    // timestamps' likelihood —; how far on the next window starts.
    fn force(&self, mel: &Mel, pcm: &[f32], lines: &[String]) -> Result<(Vec<(f32, f32)>, f32), String> {
        let len = pcm.len().min(SR * 30) as f32 / SR as f32;
        let mut steps = Steps::new(self, self.encode(mel, pcm)?)?;
        let g = &self.gen;
        let id = |k: &str, d: u32| g[k].as_u64().map_or(d, |x| x as u32);
        let (sot, no_ts) = (id("decoder_start_token_id", 50257), id("no_timestamps_token_id", 50362));
        let (eot, tb) = (self.eot as usize, no_ts as usize + 1); // (tb: the first timestamp, 0.00 s; one each 0.02 s on)
        let mut l = steps.step(&[sot])?; // (the English pack: no language, no task — and timestamps, not being told otherwise)
        let last = (tb + (len / 0.02) as usize).min(l.len() - 1); // (the window's end, as a timestamp)
        let best = |l: &[f32], from: usize| -> (usize, f32) {
            let m = l[tb..].iter().copied().fold(f32::NEG_INFINITY, f32::max);
            let sum: f32 = l[tb..].iter().map(|v| (v - m).exp()).sum();
            let t = (from.min(last)..=last).max_by(|&a, &b| l[a].total_cmp(&l[b])).unwrap_or(last);
            (t, (l[t] - m).exp() / sum)
        };
        let (mut out, mut from, mut used, mut end) = (Vec::new(), tb, 1usize, 0f32);
        for line in lines {
            // (past the last line's end, or the window's start: Whisper chains its lines, each starting where the last
            // ended, the first at the start — the true start its next likeliest)
            let (ts, p) = best(&l, from + 5);
            if l[eot] > l[ts] || (ts - tb) as f32 * 0.02 > len - 1. {
                break;
            }
            let words = self.tok.encode(&format!(" {}", line.trim()));
            if used + words.len() + 3 > 440 {
                break; // (Whisper's 448 tokens)
            }
            for t in std::iter::once(ts as u32).chain(words.iter().copied()) {
                l = steps.step(&[t])?; // (one at a time: past its first step, the net takes one token a step)
            }
            let (te, _) = best(&l, ts + 1);
            l = steps.step(&[te as u32])?;
            used += words.len() + 2;
            out.push(((ts - tb) as f32 * 0.02, p));
            (end, from) = ((te - tb) as f32 * 0.02, te);
        }
        let on = if out.is_empty() || out.len() == lines.len() { len } else { end.max(1.) };
        Ok((out, on.min(len)))
    }

    // one sentence: the encoder once, then the decoder token by token (greedy, what it's worked out kept from step to
    // step): its words, never timestamps or its non-speech symbols. The library's names go before, as if said just now:
    // Whisper then writes them as they're spelt there ("Sid Sriram", not "Sid Shriram").
    fn hear(&self, mel: &Mel, pcm: &[f32], names: &[String], wake: bool) -> Result<String, String> {
        let mut steps = Steps::new(self, self.encode(mel, pcm)?)?;
        let g = &self.gen;
        let id = |k: &str, d: u32| g[k].as_u64().map_or(d, |x| x as u32);
        let (sot, prev, no_ts) = (id("decoder_start_token_id", 50257), id("prev_sot_token_id", 50360), id("no_timestamps_token_id", 50362));
        // (as many names as 160 of its tokens hold — Whisper's limit is 224 — the first given nearest: they count most)
        let mut said: Vec<u32> = Vec::new();
        for n in names {
            let t = self.tok.encode(&format!(" {n}{}", if said.is_empty() { "." } else { "," }));
            if said.len() + t.len() > 160 {
                break;
            }
            said.splice(0..0, t);
        }
        steps.step(&if said.is_empty() { vec![sot] } else { [vec![prev], said, vec![sot]].concat() })?;
        let ids_of = |k: &str| g[k].as_array().map(|a| a.iter().filter_map(|x| x.as_u64().map(|x| x as u32)).collect::<HashSet<u32>>());
        let suppress = ids_of("suppress_tokens").unwrap_or_default();
        let begin = ids_of("begin_suppress_tokens").unwrap_or_else(|| [220, self.eot].into());
        let mut l = steps.step(&[no_ts])?; // (the English pack: no language, no task)
        let mut ids: Vec<u32> = Vec::new();
        for i in 0..48 {
            // (words and the end: never its other special tokens, nor timestamps)
            let top = (0..=self.eot).filter(|t| !suppress.contains(t) && !(i == 0 && begin.contains(t))).max_by(|a, b| l[*a as usize].total_cmp(&l[*b as usize]));
            let Some(top) = top.filter(|&t| t != self.eot) else { break };
            ids.push(top);
            let k = ids.len();
            if k > 8 && ids[k - 4..] == ids[k - 8..k - 4] {
                break; // (going round in circles)
            }
            if wake && k == 6 && !["flo", "nether", "neither", "never"].iter().any(|w| self.tok.decode(&ids, self.eot).to_lowercase().contains(w)) {
                break; // (listening for "Hey NetherFlow": six words' worth, and not it)
            }
            l = steps.step(&[top])?;
        }
        Ok(self.tok.decode(&ids, self.eot))
    }
}
