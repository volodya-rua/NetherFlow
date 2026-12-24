// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// The voice pack's recognizer: Moonshine (Useful Sensors' English Tiny or Base, MIT, made ONNX by Hugging Face's
// onnx-community) run by Windows' own ML on this computer — what's said never leaves it. Unlike Whisper it works on
// just what was said (no 30 seconds of padding) and takes the sound itself (no mel step), so it's quick on any PC. The
// library's names steer it: their tokens get a bonus while it writes, the further into a name the more. A song's lyrics
// timed (Job::Lyrics) still need Whisper's timestamps: handed to whisper.rs when the older pack's files are here.
use super::Job;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use windows::core::{Interface, HSTRING};
use windows::AI::MachineLearning::*;

const SR: usize = 16000;
const START: u32 = 1; // <s>
const END: u32 = 2; // </s>
const WORDS: usize = 32000; // (its own pieces: past them, added special tokens it never writes)
/// The encoder as Windows' ML can run it (convs_u8), made beside the pack's own once.
pub const ENC: &str = "encoder_win.onnx";
const BOOST: f32 = 2.; // (names' bonus: Moonshine's own measured 2 to 3 — never above 3, or it hears names everywhere)

/// Moonshine from `dir` on a thread of its own, answering in turn; a song's lyrics to time go to Whisper from `whisper`
/// (the older pack's folder), started only if they're asked for and its files are there.
pub fn start(dir: PathBuf, whisper: Option<PathBuf>) -> mpsc::Sender<Job> {
    let (tx, rx) = mpsc::channel::<Job>();
    std::thread::spawn(move || {
        unsafe {
            let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
        }
        let mut m = Moon::load(&dir);
        let mut wh: Option<mpsc::Sender<Job>> = None;
        let mut tree: Option<(Vec<String>, Names)> = None; // (the names' tree, made again only when they change)
        while let Ok(job) = rx.recv() {
            match job {
                Job::Ask { pcm, names, wake, reply } => {
                    if m.is_err() {
                        m = Moon::load(&dir); // (its files may have come since it was started: tried again)
                    }
                    let t0 = std::time::Instant::now();
                    let r = match &m {
                        Err(e) => Err(e.clone()),
                        Ok(m) => {
                            if !matches!(&tree, Some((n, _)) if *n == names) {
                                tree = Some((names.clone(), Names::new(&m.tok, &names)));
                            }
                            let (names, t) = tree.as_ref().map(|t| (&t.0, &t.1)).unwrap();
                            m.hear(&pcm, t, names, wake)
                        }
                    };
                    // (on stderr, beside Windows' ML's own: what it made of it and how long it took)
                    eprintln!("moonshine {:.0} ms | {r:?}", t0.elapsed().as_secs_f64() * 1e3);
                    let _ = reply.send(r);
                }
                Job::Lyrics { pcm, lines, reply } => match whisper.as_ref() {
                    Some(d) => {
                        let _ = wh.get_or_insert_with(|| super::whisper::start(d.clone())).send(Job::Lyrics { pcm, lines, reply });
                    }
                    None => {
                        let _ = reply.send(Err("timing lyrics needs Whisper's files".into()));
                    }
                },
            }
        }
    });
    tx
}

/// How many tokens a sentence of `n` samples may run to: about 6.5 a second of speech, and a few more — so a stuck
/// decoder stops (Moonshine's own rule of thumb).
pub fn cap(n: usize) -> usize {
    (n as f32 / SR as f32 * 6.5).ceil() as usize + 4
}

// ---- its tokens: SentencePiece-style BPE from tokenizer.json — a space is "▁", a word's start too; what's not a
// piece goes as its bytes, "<0x41>"
pub struct Tok {
    vocab: HashMap<String, u32>,
    by_id: Vec<String>,
    rank: HashMap<String, usize>,
}

impl Tok {
    pub fn new(json: &str) -> Result<Self, String> {
        let v: serde_json::Value = serde_json::from_str(json).map_err(|e| format!("tokenizer.json: {e}"))?;
        let m = &v["model"];
        let vocab: HashMap<String, u32> = m["vocab"].as_object().ok_or("tokenizer.json: no vocab")?.iter().filter_map(|(k, i)| Some((k.clone(), i.as_u64()? as u32))).collect();
        let mut by_id = vec![String::new(); vocab.values().max().map_or(0, |&i| i as usize + 1)];
        for (k, &i) in &vocab {
            by_id[i as usize] = k.clone();
        }
        // (its merges: "a b" or ["a", "b"], as the file's version writes them)
        let rank = m["merges"].as_array().ok_or("tokenizer.json: no merges")?.iter().enumerate().filter_map(|(i, x)| Some((x.as_str().map(str::to_string).or_else(|| Some(format!("{} {}", x[0].as_str()?, x[1].as_str()?)))?, i))).collect();
        Ok(Tok { vocab, by_id, rank })
    }

    pub fn decode(&self, ids: &[u32]) -> String {
        let mut bytes = Vec::new();
        for &id in ids {
            let Some(p) = self.by_id.get(id as usize).filter(|_| id > END && (id as usize) < WORDS) else { continue };
            match p.strip_prefix("<0x").and_then(|h| h.strip_suffix('>')).and_then(|h| u8::from_str_radix(h, 16).ok()) {
                Some(b) => bytes.push(b),
                None => bytes.extend(p.replace('▁', " ").bytes()),
            }
        }
        String::from_utf8_lossy(&bytes).trim().to_string()
    }

    // a name as it would be written mid-sentence: "▁" before it and for each space
    pub fn encode(&self, text: &str) -> Vec<u32> {
        let mut w: Vec<String> = format!("▁{}", text.replace(' ', "▁")).chars().map(String::from).collect();
        loop {
            let best = (0..w.len().saturating_sub(1)).filter_map(|i| Some((*self.rank.get(&format!("{} {}", w[i], w[i + 1]))?, i))).min();
            let Some((_, i)) = best else { break };
            let j = w.remove(i + 1);
            w[i].push_str(&j);
        }
        w.iter().flat_map(|p| match self.vocab.get(p) {
            Some(&id) => vec![id],
            None => p.bytes().filter_map(|b| self.vocab.get(&format!("<0x{b:02X}>")).copied()).collect(),
        }).collect()
    }
}

// ---- the names it's steered to: a tree of their tokens. Each token that would carry on a name begun (or start one)
// gets boost × (1 + ln depth) — a name's third token more than its first
pub struct Names {
    kids: Vec<HashMap<u32, usize>>,
    depth: Vec<usize>,
}

impl Names {
    pub fn new(tok: &Tok, names: &[String]) -> Self {
        let mut t = Names { kids: vec![HashMap::new()], depth: vec![0] };
        for n in names {
            let mut at = 0;
            for id in tok.encode(n.trim()) {
                at = match t.kids[at].get(&id) {
                    Some(&k) => k,
                    None => {
                        t.kids.push(HashMap::new());
                        t.depth.push(t.depth[at] + 1);
                        let k = t.kids.len() - 1;
                        t.kids[at].insert(id, k);
                        k
                    }
                };
            }
        }
        t
    }

    /// The bonus for each token that carries on from where it is (`on`: the names begun) or starts a name.
    pub fn bonus(&self, on: &[usize], boost: f32) -> HashMap<u32, f32> {
        let mut out: HashMap<u32, f32> = HashMap::new();
        for &n in on.iter().chain([&0]) {
            for (&id, &k) in &self.kids[n] {
                let b = boost * (1. + (self.depth[k] as f32).ln());
                let e = out.entry(id).or_insert(0.);
                *e = e.max(b);
            }
        }
        out
    }

    /// Where it is after `id`: the names it carried on, or started.
    pub fn step(&self, on: &[usize], id: u32) -> Vec<usize> {
        on.iter().chain([&0]).filter_map(|&n| self.kids[n].get(&id).copied()).collect()
    }
}

// ---- Windows' own ML (ONNX Runtime 1.17) has no ConvInteger for int8 weights, only uint8: the encoder's three convs'
// weights and zero points moved up by 128 into uint8 — (x - xz)(w - wz) the same — a copy made once beside the file.
// A bare protobuf walk: ModelProto's graph (7), its nodes (1: inputs 1, op 4) and initializers (5: dims 1, type 2,
// name 8, int32_data 5, raw_data 9).
fn varint(b: &[u8], i: &mut usize) -> Option<u64> {
    let (mut v, mut s) = (0u64, 0);
    loop {
        let c = *b.get(*i)?;
        *i += 1;
        v |= ((c & 0x7f) as u64) << s;
        s += 7;
        if c < 0x80 {
            return Some(v);
        }
    }
}

fn put(out: &mut Vec<u8>, mut v: u64) {
    while v >= 0x80 {
        out.push(v as u8 | 0x80);
        v >>= 7;
    }
    out.push(v as u8);
}

// a message's fields: (number, wire type, its whole bytes, its value's bytes (length-delimited) or varint)
fn fields(b: &[u8]) -> Option<Vec<(u64, u64, &[u8], &[u8], u64)>> {
    let (mut i, mut out) = (0, Vec::new());
    while i < b.len() {
        let at = i;
        let k = varint(b, &mut i)?;
        let (f, t) = (k >> 3, k & 7);
        let (val, v) = match t {
            0 => (&b[i..i], varint(b, &mut i)?),
            2 => {
                let l = varint(b, &mut i)? as usize;
                i += l;
                (b.get(i - l..i)?, 0)
            }
            5 => (b.get(i..i + 4).map(|_| &b[i..i])?, { i += 4; 0 }),
            1 => (b.get(i..i + 8).map(|_| &b[i..i])?, { i += 8; 0 }),
            _ => return None,
        };
        out.push((f, t, &b[at..i], val, v));
    }
    Some(out)
}

fn field(out: &mut Vec<u8>, f: u64, v: &[u8]) {
    put(out, f << 3 | 2);
    put(out, v.len() as u64);
    out.extend_from_slice(v);
}

pub fn convs_u8(b: &[u8]) -> Option<Vec<u8>> {
    let top = fields(b)?;
    let g = top.iter().find(|x| x.0 == 7)?.3;
    let gf = fields(g)?;
    let mut want = std::collections::HashSet::new();
    for n in gf.iter().filter(|x| x.0 == 1) {
        let nf = fields(n.3)?;
        if nf.iter().any(|x| x.0 == 4 && x.3 == b"ConvInteger") {
            let ins: Vec<&[u8]> = nf.iter().filter(|x| x.0 == 1).map(|x| x.3).collect();
            want.extend([ins.get(1).copied(), ins.get(3).copied()].into_iter().flatten());
        }
    }
    let mut graph = Vec::new();
    for x in &gf {
        let tf = if x.0 == 5 { fields(x.3)? } else { Vec::new() };
        let name = tf.iter().find(|y| y.0 == 8).map(|y| y.3);
        if !name.is_some_and(|n| want.contains(n)) || !tf.iter().any(|y| y.0 == 2 && y.4 == 3) {
            graph.extend_from_slice(x.2);
            continue;
        }
        // (an int8 one: its values, raw or as int32s, each up by 128, as uint8)
        let mut vals: Vec<u8> = tf.iter().filter(|y| y.0 == 9).flat_map(|y| y.3.iter().map(|v| v ^ 0x80)).collect();
        for y in tf.iter().filter(|y| y.0 == 5) {
            if y.1 == 0 {
                vals.push((y.4 as i64 as i8 as u8) ^ 0x80);
            } else {
                let mut i = 0;
                while i < y.3.len() {
                    vals.push((varint(y.3, &mut i)? as i64 as i8 as u8) ^ 0x80);
                }
            }
        }
        let mut t = Vec::new();
        for y in tf.iter().filter(|y| y.0 == 1) {
            t.extend_from_slice(y.2);
        }
        put(&mut t, 2 << 3);
        put(&mut t, 2);
        field(&mut t, 8, name?);
        field(&mut t, 9, &vals);
        field(&mut graph, 5, &t);
    }
    let mut out = Vec::new();
    for x in &top {
        if x.0 == 7 {
            field(&mut out, 7, &graph);
        } else {
            out.extend_from_slice(x.2);
        }
    }
    Some(out)
}

// ---- the nets: the encoder once a sentence, the merged decoder (what it's worked out kept) token by token
struct Moon {
    enc: LearningModelSession,
    dec: LearningModelSession,
    past_names: Vec<String>,
    head: i64,
    tok: Tok,
}

fn msg(e: windows::core::Error) -> String {
    e.message()
}

impl Moon {
    fn load(dir: &Path) -> Result<Self, String> {
        let tok = Tok::new(&std::fs::read_to_string(dir.join("tokenizer.json")).map_err(|e| format!("tokenizer.json: {e}"))?)?;
        let net = |n: &str| LearningModel::LoadFromFilePath(&HSTRING::from(dir.join(n).as_path())).map_err(|e| format!("{n}: {}", e.message()));
        if !dir.join(ENC).is_file() {
            let b = std::fs::read(dir.join("encoder_model_int8.onnx")).map_err(|e| format!("encoder_model_int8.onnx: {e}"))?;
            let fixed = convs_u8(&b).ok_or("encoder_model_int8.onnx: not readable")?;
            std::fs::write(dir.join(format!("{ENC}.part")), fixed).and_then(|_| std::fs::rename(dir.join(format!("{ENC}.part")), dir.join(ENC))).map_err(|e| e.to_string())?;
            let _ = std::fs::remove_file(dir.join("encoder_model_int8.onnx")); // (not two copies of it: the pack counts ours as it — pack_here)
        }
        let (em, dm) = (net(ENC)?, net("decoder_model_merged_int8.onnx")?);
        let cpu = LearningModelDevice::Create(LearningModelDeviceKind::Cpu).map_err(msg)?;
        let enc = LearningModelSession::CreateFromModelOnDevice(&em, &cpu).map_err(msg)?;
        let dec = LearningModelSession::CreateFromModelOnDevice(&dm, &cpu).map_err(msg)?;
        let ins = dm.InputFeatures().map_err(msg)?;
        let (mut past_names, mut head) = (Vec::new(), 36);
        for i in 0..ins.Size().map_err(msg)? {
            let f = ins.GetAt(i).map_err(msg)?;
            let n = f.Name().map_err(msg)?.to_string();
            if n.starts_with("past_key_values") {
                // (each head's width: Tiny's 36, Base's 52 — read from the net)
                if let Some(d) = f.cast::<TensorFeatureDescriptor>().ok().and_then(|t| t.Shape().ok()?.GetAt(3).ok()).filter(|&d| d > 0) {
                    head = d;
                }
                past_names.push(n);
            }
        }
        Ok(Moon { enc, dec, past_names, head, tok })
    }

    fn hear(&self, pcm: &[f32], tree: &Names, names: &[String], wake: bool) -> Result<String, String> {
        // (the sound itself, a second at least — the encoder's shortest)
        let mut x = pcm.to_vec();
        x.resize(x.len().max(SR), 0.);
        let b = LearningModelBinding::CreateFromSession(&self.enc).map_err(msg)?;
        b.Bind(&HSTRING::from("input_values"), &TensorFloat::CreateFromShapeArrayAndDataArray(&[1, x.len() as i64], &x).map_err(msg)?).map_err(msg)?;
        let hidden = self.enc.Evaluate(&b, &HSTRING::new()).and_then(|r| r.Outputs()?.Lookup(&HSTRING::from("last_hidden_state"))?.cast::<TensorFloat>()).map_err(msg)?;
        // (nothing worked out yet: Windows' ML won't take an empty tensor — one of nought the first step never reads)
        let none = TensorFloat::CreateFromShapeArrayAndDataArray(&[1, 8, 1, self.head], &vec![0.; 8 * self.head as usize]).map_err(msg)?;
        let (mut past, mut on, mut ids): (Option<HashMap<String, TensorFloat>>, Vec<usize>, Vec<u32>) = (None, Vec::new(), Vec::new());
        let mut last = START;
        for _ in 0..cap(pcm.len()) {
            let b = LearningModelBinding::CreateFromSession(&self.dec).map_err(msg)?;
            b.Bind(&HSTRING::from("input_ids"), &TensorInt64Bit::CreateFromShapeArrayAndDataArray(&[1, 1], &[last as i64]).map_err(msg)?).map_err(msg)?;
            b.Bind(&HSTRING::from("encoder_hidden_states"), &hidden).map_err(msg)?;
            b.Bind(&HSTRING::from("use_cache_branch"), &TensorBoolean::CreateFromShapeArrayAndDataArray(&[1], &[past.is_some()]).map_err(msg)?).map_err(msg)?;
            for n in &self.past_names {
                b.Bind(&HSTRING::from(n.as_str()), past.as_ref().and_then(|p| p.get(n)).unwrap_or(&none)).map_err(msg)?;
            }
            let outs = self.dec.Evaluate(&b, &HSTRING::new()).and_then(|r| r.Outputs()).map_err(msg)?;
            let logits = outs.Lookup(&HSTRING::from("logits")).and_then(|t| t.cast::<TensorFloat>()).map_err(msg)?;
            let mut row = vec![0f32; WORDS];
            logits.GetAsVectorView().and_then(|v| v.GetMany(0, &mut row)).map_err(msg)?;
            let mut kept = HashMap::new();
            for n in &self.past_names {
                // (the sound's own: worked out once, at the first step)
                let t = match past.as_ref().and_then(|p| p.get(n)).filter(|_| n.contains(".encoder.")) {
                    Some(t) => t.clone(),
                    None => outs.Lookup(&HSTRING::from(n.replace("past_key_values", "present"))).and_then(|t| t.cast::<TensorFloat>()).map_err(msg)?,
                };
                kept.insert(n.clone(), t);
            }
            past = Some(kept);
            for (id, b) in tree.bonus(&on, BOOST) {
                if let Some(v) = row.get_mut(id as usize) {
                    *v += b;
                }
            }
            let top = (END..WORDS as u32).max_by(|a, b| row[*a as usize].total_cmp(&row[*b as usize])).unwrap_or(END);
            if top == END {
                break;
            }
            ids.push(top);
            on = tree.step(&on, top);
            last = top;
            let k = ids.len();
            if k > 8 && ids[k - 4..] == ids[k - 8..k - 4] {
                break; // (going round in circles)
            }
            if wake && k == 6 && !["flo", "nether", "neither", "never"].iter().any(|w| self.tok.decode(&ids).to_lowercase().contains(w)) {
                break; // (listening for "Hey NetherFlow": six tokens' worth, and not it)
            }
        }
        Ok(respell(&self.tok.decode(&ids), names))
    }
}

/// The library's names written as they're spelt there ("night drive" → "Night Drive"), whole words only, longest first.
pub fn respell(text: &str, names: &[String]) -> String {
    let mut out = text.to_string();
    let mut ns: Vec<&String> = names.iter().filter(|n| !n.trim().is_empty()).collect();
    ns.sort_by_key(|n| std::cmp::Reverse(n.len()));
    for n in ns {
        let (low, nl) = (out.to_lowercase(), n.trim().to_lowercase());
        if low.len() != out.len() || nl.len() != n.trim().len() {
            continue; // (a letter whose lowercase is a different length: left as heard)
        }
        let edge = |i: usize| i == 0 || i >= low.len() || !low[..i].chars().last().is_some_and(char::is_alphanumeric) || !low[i..].chars().next().is_some_and(char::is_alphanumeric);
        if let Some(i) = low.match_indices(&nl).map(|m| m.0).find(|&i| edge(i) && edge(i + nl.len())) {
            out.replace_range(i..i + nl.len(), n.trim());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    // a tiny tokenizer.json of its shape: pieces, merges as pairs, byte pieces
    fn tok() -> Tok {
        let mut v = serde_json::Map::new();
        for (i, p) in ["<unk>", "<s>", "</s>", "▁", "P", "l", "a", "y", "Pl", "ay", "▁Pl", "▁Play", "▁S", "▁Sh", "h", "S"].iter().enumerate() {
            v.insert(p.to_string(), (i as u64).into());
        }
        for b in 0..=255u64 {
            v.insert(format!("<0x{b:02X}>"), (100 + b).into());
        }
        let j = serde_json::json!({ "model": { "vocab": v, "merges": [["P", "l"], ["a", "y"], ["▁", "Pl"], ["▁Pl", "ay"], "▁ S", "▁S h"] } });
        Tok::new(&j.to_string()).unwrap()
    }

    #[test]
    fn tokens() {
        let t = tok();
        assert_eq!(t.encode("Play"), vec![11], "merged by rank into one piece, ▁ in front");
        assert_eq!(t.encode("Play Sh"), vec![11, 13], "a space is ▁");
        let e = t.encode("é");
        assert_eq!(e, vec![3, 100 + 0xC3, 100 + 0xA9], "what's not a piece goes as its bytes");
        assert_eq!(t.decode(&[1, 11, 13, 2]), "Play Sh", "▁ back to spaces, the start's dropped, specials never shown");
        assert_eq!(t.decode(&[11, 3, 100 + 0xC3, 100 + 0xA9]), "Play é", "byte pieces back to their character");
    }

    #[test]
    fn names_steer() {
        let t = tok();
        let n = Names::new(&t, &["Play Sh".into()]);
        let b = n.bonus(&[], BOOST);
        assert_eq!(b.get(&11), Some(&BOOST), "a name's first token: the boost");
        assert_eq!(b.get(&13), None, "not its second, till it's begun");
        let on = n.step(&[], 11);
        let b = n.bonus(&on, BOOST);
        assert!((b[&13] - BOOST * (1. + 2f32.ln())).abs() < 1e-5, "further in, more");
        assert!(n.step(&on, 5).is_empty(), "a token off the name ends it");
    }

    #[test]
    fn names_spelt() {
        let n = vec!["Night Drive".to_string(), "Drive".to_string()];
        assert_eq!(respell("Play night drive.", &n), "Play Night Drive.");
        assert_eq!(respell("Play overdrive", &n), "Play overdrive", "whole words only");
    }

    #[test]
    fn the_cap() {
        assert_eq!(cap(0), 4);
        assert_eq!(cap(SR * 2), 17, "two seconds: 13 tokens and a few more");
        assert!(cap(SR * 30) < 200, "never runs on");
    }
}
