// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// Lyrics timed by the line (or timed to the line by listening: listen.rs) timed by the word, on this computer: the song
// played through the app's own door is listened to — how loud its singing's pitches are and where they swell, every 10 ms —
// and each line's words laid in the time the line is sung, by their syllables, each start drawn to where the sound swells
// (the best way of placing them in order, by dynamic programming). Put on the lyrics as the word-timed kind are (each
// word lit as it's sung), and kept for the song (netherflow.wt4.<the song>; wt. was the first tuning, its words 0.3 s late, wt2. the second, a said line's words 0.3 s early, wt3. on lines moved by a drift their voice didn't show: left alone, timed again), so it's done once. Quietly in the
// background: below the screen's own thread, a second or two of a song at most. A line it couldn't hear, or hear well,
// stays as it was (its words spread by the song's pace). The song's sound never leaves this computer.
// ponytail: Whisper's own word timing isn't there (its net gives none, and a word told as a segment of its own came back
// a second long, chained) and the AI karaoke's voice stem is made only while Sing plays — the song's own mix is listened to
// in the voice's bands; a stem to listen to instead when the engine can hand one over.
use super::listen::{decode, keep_order, stamp};
use super::{timing, Lyr, Msg};
use crate::App;
use std::sync::atomic::Ordering;
use std::sync::{mpsc, Arc};

/// What it remembers: App.lyrics.words.
#[derive(Default)]
pub struct State {
    tried: (u64, (usize, i64)), // (the song start and its lyrics — Lyr::ident — listened to, or being)
    soon: Option<(u64, mpsc::Receiver<Heard>)>, // (a song start's sound, heard while its whole answer was still coming)
    timing: Option<u64>,        // (…being listened to now: that song start)
    log: String,                // (how their words went, for the tests' log)
    fit: (u64, String),         // (how their timing went: for which song start)
}

// a song's sound as it's listened to (or why it couldn't be), and its frames
type Heard = Result<(Vec<f32>, Feats), String>;

/// The answer, back on the screen's thread (Msg::Worded): for which song start and lyrics, kept under which keys (their
/// fit, their words), the lines' texts it was for, how far they were off — when that was listened for: 0 when they fit
/// or it couldn't tell, and how that went —, each line's words' (start, end) — none for a line left as it was; Err when
/// not wanted ("") or not heard — and how that went.
pub struct Done {
    load: u64,
    id: (usize, i64),
    keys: (String, String),
    lines: Vec<String>,
    shift: Option<(Vec<f64>, String)>, // (each line's move)
    keep: bool,                        // (…moved by it and kept: false while the voice is still to be heard, or couldn't be)
    t: Result<Vec<Vec<(f64, f64)>>, String>,
    how: String,
}

impl App {
    /// Every frame (voice.rs's tick; keep it quick): the song playing's timed lyrics, four lines or more, listened to once
    /// its stream is here through the app's own door: whether they fit the song at all — moved onto it when they're surely
    /// early or late (fit: the user's "few songs have lyrics but have the timing wrong", 19 Dec) —, then, timed by the
    /// line only, their words. What was kept for the song is used at once. (After the lines' own timing, where those were
    /// being found: listen.rs.)
    pub fn lyrics_words(&mut self) {
        let st = &self.lyrics;
        if st.words.timing.is_some() || st.listen.timing.is_some() {
            return;
        }
        let (load, asking) = (st.load, st.asking);
        let soon = self.lyrics.words.soon.take_if(|s| s.0 != load || !asking).filter(|s| s.0 == load);
        let Some(l) = self.lyrics_own().filter(|l| l.synced && l.lines.len() >= 4).cloned() else { return };
        let id = l.ident();
        if self.lyrics.words.tried == (load, id) || !l.keep && (!asking || self.lyrics.words.soon.is_some()) {
            return;
        }
        let Some(cur) = self.pl.current.clone() else { return };
        let song = crate::search::song_key(&cur);
        // (ls3: how they fit, each line moved only where its own voice shows it — 21 Dec; ls. and ls2. kept from before: looked at again)
        let keys = (format!("netherflow.ls3.{song}"), format!("netherflow.wt4.{song}"));
        let now = self.lyrics.now.clone();
        let hear = move |url: &str| -> Heard {
            let pcm = decode(url, &|| now.load(Ordering::Relaxed) != load)?;
            let f = Feats::of(&pcm);
            Ok((pcm, f))
        };
        // (the first answer shown, the whole one on its way: a song not listened to before will be, so it's heard meanwhile)
        if !l.keep {
            let new = self.store.get(&keys.0).is_empty() && self.store.get(&format!("{}.nv", keys.0)).is_empty();
            if let Some(url) = self.heard().filter(|_| new) {
                let (tx, rx) = mpsc::channel();
                self.lyrics.words.soon = Some((load, rx));
                std::thread::spawn(move || {
                    quiet();
                    let _ = tx.send(hear(&url));
                });
            }
            return;
        }
        if l.shift.get().is_none() {
            // (kept for these very lyrics — as many lines, the first starting where it did —: moved at once)
            // ([by, lines, first] — or with each line's own move after: [by, lines, first, [moves]])
            let read = |k: &str| {
                self.store.json(k).as_array().filter(|a| (3..=4).contains(&a.len()) && a[1].as_u64() == Some(id.0 as u64) && a[2].as_i64() == Some(id.1)).and_then(|a| {
                    let by = a[0].as_f64()?;
                    Some(match a.get(3).and_then(|m| m.as_array()) {
                        Some(m) => m.iter().map(|x| x.as_f64()).collect::<Option<Vec<f64>>>().filter(|m| m.len() == id.0)?,
                        None => vec![by; id.0],
                    })
                })
            };
            // (or unsure by the whole mix with no voice pack to split it — ".nv": used while there's still none, so each play
            // doesn't fetch the song again through the door only to find that out; looked at again once there is one)
            let kept = read(&keys.0).or_else(|| self.sing_nets().is_none().then(|| read(&format!("{}.nv", keys.0))).flatten());
            if let Some(by) = kept {
                self.lyrics.words.fit = (load, format!("kept {:+.2}..{:+.2}", by.first().unwrap_or(&0.), by.last().unwrap_or(&0.)));
                return self.fit_apply(load, id, &by);
            }
        }
        let texts: Vec<String> = l.lines.iter().map(|x| x.text.split_whitespace().collect::<Vec<_>>().join(" ")).collect();
        if l.shift.get().is_some() {
            if l.words {
                return self.lyrics.words.tried = (load, id); // (all done)
            }
            let kept: Option<Vec<Vec<(f64, f64)>>> = self.store.json(&keys.1).as_array().and_then(|a| {
                a.iter().map(|r| r.as_array().and_then(|r| r.chunks(2).map(|p| Some((p.first()?.as_f64()?, p.get(1)?.as_f64()?))).collect())).collect()
            });
            if let Some(t) = kept.filter(|t| t.len() == texts.len()) {
                self.lyrics.words.tried = (load, id);
                self.lyrics.words.log = "kept".into();
                return self.words_apply(load, &texts, &t);
            }
        }
        let Some(url) = self.heard() else { return };
        self.lyrics.words.tried = (load, id);
        self.lyrics.words.timing = Some(load);
        let (fit_too, words_too) = (l.shift.get().is_none(), !l.words);
        if words_too {
            self.lyrics.words.log = "timing".into();
        }
        if fit_too {
            self.lyrics.words.fit = (load, "listening".into());
        }
        let (dur, lines, nets) = (self.clock().1, l.lines.clone(), self.sing_nets());
        let (now, tx, ctx) = (self.lyrics.now.clone(), self.tx.clone(), self.ctx.clone());
        let words: Vec<Vec<String>> = texts.iter().map(|x| x.split(' ').map(String::from).collect()).collect();
        std::thread::spawn(move || {
            quiet();
            let t0 = std::time::Instant::now();
            let soon = soon.and_then(|s| s.1.recv().ok()?.ok());
            let heard = soon.map_or_else(|| hear(&url), Ok).map(|(pcm, f)| {
                let found = fit_too.then(|| fit(&f, &lines, pcm.len() as f64 / RATE));
                let by = found.flatten().filter(|b| b.abs() >= 0.25).unwrap_or(0.);
                let secs = t0.elapsed().as_secs_f32();
                let shift = found.map(|b| (vec![by; lines.len()], format!("{} | {secs:.1} s", b.map_or("unsure".into(), |b| if by == 0. { format!("fits ({b:+.2})") } else { format!("moved {b:+.2}") }))));
                let moved: Vec<timing::Line> = lines.iter().enumerate().map(|(i, x)| timing::Line { t: x.t + shift.as_ref().map_or(0., |s| s.0[i]), ..x.clone() }).collect();
                (pcm, found == Some(None), shift, words_too.then(|| place(&f, &spans(&moved, dur), &words)))
            });
            let (pcm, unsure, shift, t) = match heard {
                Ok((pcm, unsure, shift, w)) => (Some(pcm), unsure, shift, w.ok_or_else(String::new)),
                Err(e) => (None, false, None, Err(e)),
            };
            let how = t.as_ref().map_or(String::new(), |t| format!("{} of {} lines | {:.1} s", t.iter().filter(|x| !x.is_empty()).count(), t.len(), t0.elapsed().as_secs_f32()));
            let t = t.and_then(|t| if t.iter().filter(|x| !x.is_empty()).count() * 10 < t.len() * 3 { Err("too few of its lines heard well".to_string()) } else { Ok(t) });
            // (unsure: the words first, as they are — the lines moved, and kept, only once the voice alone has been heard)
            let send_as = |k: String, shift, keep, t| {
                let _ = tx.send(crate::Msg::Lyrics(Msg::Worded(Done { load, id, keys: (k, keys.1.clone()), lines: texts.clone(), shift, keep, t, how: how.clone() })));
                ctx.request_repaint();
            };
            let send = |shift, keep, t| send_as(keys.0.clone(), shift, keep, t);
            let (Some(pcm), Some((m, how)), true) = (pcm, shift.clone(), unsure) else { return send(shift, true, t) };
            // (no voice pack: kept apart, as ".nv" — lyrics_words —, till there's one)
            let Some(nets) = nets else { return send_as(format!("{}.nv", keys.0), Some((m, format!("{how} | no voice pack"))), true, t) };
            send(Some((m.clone(), format!("{how} | splitting the voice"))), false, t);
            // (the whole mix couldn't tell: the voice alone, by the AI karaoke's Spleeter, heard where it comes in — the
            // lines moved onto that where the two clearly agree; the words move with their lines)
            let t1 = std::time::Instant::now();
            let Some(v) = voice16(&pcm, &nets, &|| now.load(Ordering::Relaxed) != load) else { return send(Some((m, format!("{how} | no voice"))), false, Err(String::new())) };
            let split = t1.elapsed().as_secs_f32();
            let (by, how) = match onto_voice(&lines, &Feats::of(&v)) {
                Some(by) => (by.clone(), format!("voice moved {:+.2}..{:+.2} | split {split:.1} s", by.first().unwrap_or(&0.), by.last().unwrap_or(&0.))),
                None => (m, format!("{how} | voice fits | split {split:.1} s")),
            };
            send(Some((by, how)), true, Err(String::new()));
        });
    }

    // the answer: kept for the song, and put to its lyrics if they're still the ones playing — first how they fit (the
    // words timed before to their old timing let go when they're moved), then their words
    pub(super) fn lyrics_worded(&mut self, d: Done) {
        if self.lyrics.words.timing == Some(d.load) {
            self.lyrics.words.timing = None;
        }
        let now = d.load == self.lyrics.load;
        if let Some((by, how)) = d.shift {
            if now {
                self.lyrics.words.fit = (d.load, how);
            }
            if !d.keep {
                return self.lyrics_worded(Done { shift: None, ..d });
            }
            let r = |x: f64| (x * 100.).round() / 100.;
            let one = by.iter().all(|x| *x == by[0]);
            let first = by.first().copied().unwrap_or(0.);
            self.store.set(&d.keys.0, if one { serde_json::json!([first, d.id.0, d.id.1]) } else { serde_json::json!([r(first), d.id.0, d.id.1, by.iter().map(|x| r(*x)).collect::<Vec<_>>()]) });
            keep_order(&mut self.store, &d.keys.0);
            if by.iter().any(|x| *x != 0.) {
                self.store.set(&d.keys.1, serde_json::Value::Null);
            }
            self.fit_apply(d.load, d.id, &by);
        }
        match d.t {
            Ok(t) => {
                if now {
                    self.lyrics.words.log = format!("timed | {} | at {}", d.how, t.iter().map(|r| r.iter().map(|p| format!("{:.2}-{:.2}", p.0, p.1)).collect::<Vec<_>>().join(" ")).collect::<Vec<_>>().join(" / "));
                }
                let flat: Vec<Vec<f64>> = t.iter().map(|r| r.iter().flat_map(|p| [(p.0 * 100.).round() / 100., (p.1 * 100.).round() / 100.]).collect()).collect();
                self.store.set(&d.keys.1, flat);
                keep_order(&mut self.store, &d.keys.1);
                self.words_apply(d.load, &d.lines, &t);
            }
            Err(why) if now && !why.is_empty() => self.lyrics.words.log = format!("not timed | {why}{}{}", if d.how.is_empty() { "" } else { " | " }, d.how),
            Err(_) => {}
        }
    }

    // the lyrics playing moved to fit the song — each line `by[i]` seconds — if they're still the ones it's for, not moved
    // yet (moved by 0: looked at, as they were)
    fn fit_apply(&mut self, load: u64, id: (usize, i64), by: &[f64]) {
        let (at, st) = (self.t, &mut self.lyrics);
        let Some(l) = st.lyr.clone().filter(|l| st.load == load && l.shift.get().is_none() && l.ident() == id && l.lines.len() == by.len()) else { return };
        if by.iter().all(|x| *x == 0.) {
            let _ = l.shift.set(0.); // (as they were: nothing on the stage changes)
            return;
        }
        let moved = Arc::new(l.moved(by));
        if let Some(k) = st.kept.get_mut(&st.song).filter(|k| Arc::ptr_eq(k, &l)) {
            *k = moved.clone();
        }
        super::put(st, moved, at);
    }

    // the words' times put on the lyrics: as the word-timed kind (each line's words stamped, their ends as heard) — if it's
    // still the song start they're for, still those lines
    fn words_apply(&mut self, load: u64, texts: &[String], t: &[Vec<(f64, f64)>]) {
        let now = self.t;
        let st = &mut self.lyrics;
        let Some(l) = st.lyr.clone().filter(|l| st.load == load && l.synced && !l.words && l.lines.iter().map(|x| x.text.split_whitespace().collect::<Vec<_>>().join(" ")).eq(texts.iter().cloned())) else { return };
        let raw: Vec<String> = l
            .lines
            .iter()
            .zip(t)
            .map(|(x, w)| {
                let ws: Vec<&str> = x.text.split_whitespace().collect();
                if w.len() == ws.len() {
                    let at = |s: f64| stamp(s).replace('[', "<").replace(']', ">");
                    format!("{}{}", stamp(x.t), ws.iter().zip(w).map(|(a, b)| format!("{}{a}", at(b.0))).collect::<Vec<_>>().join(" "))
                } else {
                    format!("{}{}", stamp(x.t), x.text)
                }
            })
            .collect();
        let mut timed = Lyr::new(&raw.join("\n"), false, "", &l.kind, &l.src, l.note, l.keep, &[]);
        if timed.lines.len() != l.lines.len() || !timed.words {
            return;
        }
        for (line, w) in timed.lines.iter_mut().zip(t) {
            if line.words.len() == w.len() && !w.is_empty() {
                for (a, b) in line.words.iter_mut().zip(w) {
                    a.e = (b.1 * 100.).round() / 100.;
                }
                line.end = line.words.last().map_or(f64::NAN, |x| x.e);
            }
        }
        (timed.credit, timed.dur, timed.shift) = (l.credit.clone(), l.dur, l.shift.clone());
        let timed = Arc::new(timed);
        st.kept.insert(st.song.clone(), timed.clone());
        super::put(st, timed, now);
    }

    /// Its line in the tests' log: how the song's words were timed, once they've been tried.
    pub(super) fn words_log(&self) -> Option<String> {
        let w = &self.lyrics.words;
        (w.tried.0 == self.lyrics.load && !w.log.is_empty()).then(|| format!("   lyrics words {}", w.log))
    }

    /// And how they fit the song: kept, being listened to, fitting, moved — or unsure.
    pub(super) fn fit_log(&self) -> Option<String> {
        let f = &self.lyrics.words.fit;
        (f.0 == self.lyrics.load && !f.1.is_empty()).then(|| format!("   lyrics fit {}", f.1))
    }
}

// this thread below the others: the song's listening is never in the way of the screen's
#[cfg(windows)]
pub(super) fn quiet() {
    use windows::Win32::System::Threading::*;
    unsafe {
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL);
    }
}
#[cfg(not(windows))]
pub(super) fn quiet() {}

// where each line is sung (seconds): from its start to the next line's — the last, to the song's end —, none longer than 15 s
// (a gap before the next line isn't singing)
fn spans(ls: &[timing::Line], dur: f64) -> Vec<(f64, f64)> {
    ls.iter()
        .enumerate()
        .map(|(i, l)| {
            let next = ls.get(i + 1).map_or(if dur > l.t { dur } else { l.t + 8. }, |n| n.t);
            (l.t, next.min(l.t + 15.).max(l.t + 0.5))
        })
        .collect()
}

const RATE: f64 = 16000.;
const HOP: usize = 160; // (10 ms)

// the song as it's listened to, a frame each 10 ms: how loud the voice's pitches are (300 Hz to 3.5 kHz, dB), and how much
// they swell there (0 to 1: the rise over 40 ms of four bands — 400, 1000, 2200 and 4500 Hz —, a word's start)
struct Feats {
    e: Vec<f32>,
    on: Vec<f32>,
}

impl Feats {
    fn of(pcm: &[f32]) -> Feats {
        // (a band-pass biquad each, RBJ's: constant 0 dB peak)
        let band = |f0: f64, q: f64| {
            let w = 2. * std::f64::consts::PI * f0 / RATE;
            let al = w.sin() / (2. * q);
            let a0 = 1. + al;
            [al / a0, 0., -al / a0, -2. * w.cos() / a0, (1. - al) / a0]
        };
        let bands = [band(400., 1.2), band(1000., 1.2), band(2200., 1.2), band(4500., 1.2)];
        let n = pcm.len() / HOP;
        let mut db = vec![vec![0f32; n]; 4];
        for (b, c) in bands.iter().enumerate() {
            let (mut x1, mut x2, mut y1, mut y2) = (0f64, 0f64, 0f64, 0f64);
            for (f, chunk) in pcm.chunks_exact(HOP).enumerate() {
                let mut sum = 0f64;
                for &x in chunk {
                    let x = x as f64;
                    let y = c[0] * x + c[2] * x2 - c[3] * y1 - c[4] * y2;
                    (x2, x1, y2, y1) = (x1, x, y1, y);
                    sum += y * y;
                }
                db[b][f] = (10. * (sum / HOP as f64 + 1e-9).log10()) as f32;
            }
        }
        let e = (0..n).map(|f| (10. * db[..3].iter().map(|d| 10f32.powf(d[f] / 10.)).sum::<f32>().log10()).max(-90.)).collect();
        let w = [0.8, 1.2, 1., 0.5];
        let mean = |d: &[f32], a: usize, b: usize| d[a..b].iter().sum::<f32>() / (b - a) as f32;
        let on = (0..n)
            .map(|f| {
                if f < 4 || f + 4 > n {
                    return 0.;
                }
                (0..4).map(|b| w[b] * ((mean(&db[b], f, f + 4) - mean(&db[b], f - 4, f)).clamp(0., 12.) / 12.)).sum::<f32>() / w.iter().sum::<f32>()
            })
            .collect();
        Feats { e, on }
    }
}

// Where the voice's bands swell, every 10 ms: their rise less its 1 s average, smoothed to 50 ms (fit, onto_voice).
fn swells(f: &Feats) -> Vec<f64> {
    let n = f.on.len();
    let mut c = vec![0f64; n + 1];
    for i in 0..n {
        c[i + 1] = c[i] + f.on[i] as f64;
    }
    let hp: Vec<f64> = (0..n).map(|i| f.on[i] as f64 - (c[(i + 51).min(n)] - c[i.saturating_sub(50)]) / 101.).collect();
    let bell: Vec<f64> = (-20..=20).map(|k| (-0.5 * (k as f64 / 5.).powi(2)).exp()).collect();
    let inside = |j: i64| (0..n as i64).contains(&j);
    (0..n as i64).map(|i| (-20..=20i64).filter(|k| inside(i + k)).map(|k| bell[(k + 20) as usize] * hp[(i + k) as usize]).sum()).collect()
}

// Where the voice alone comes back, every 10 ms, smoothed to 50 ms: within 22 dB of its loud end (the top 5 %) for
// 50 ms after 100 ms or more under that — the moments a rapped line starts, where its every syllable swells alike
// (onto_voice; found on Silence, 21 Dec).
fn comebacks(f: &Feats) -> Vec<f64> {
    let n = f.e.len();
    let mut s = f.e.clone();
    s.sort_by(f32::total_cmp);
    let Some(&top) = s.get(n * 95 / 100) else { return Vec::new() };
    let on = |i: usize| f.e[i] > top - 22.;
    let pulse: Vec<bool> = (0..n).map(|i| i >= 10 && i + 5 <= n && !(i - 10..i).any(on) && (i..i + 5).all(on)).collect();
    #[cfg(test)]
    if std::env::var("NF_DUMP").is_ok() {
        println!("comebacks {:?}", (0..n).filter(|&i| pulse[i]).map(|i| i as f64 / 100.).collect::<Vec<_>>());
    }
    (0..n as i64).map(|i| (-20..=20i64).filter(|k| (0..n as i64).contains(&(i + k)) && pulse[(i + k) as usize]).map(|k| (-0.5 * (k as f64 / 5.).powi(2)).exp()).sum()).collect()
}

// How far timed lyrics are off the song, as listening finds it (seconds to move them: + later; None: it can't tell): the
// moments their words start — their lines', without words — against where the voice's bands swell (less their 1 s
// average, smoothed to 50 ms), every move within a minute tried. Taken only when the best stands out — by 0.8 of the
// spread over the next best more than 0.4 s from it — and keeps the lines inside the song. Tried on the user's saved
// songs (19 Dec): sure of 39 of 102, their own lyrics fitting (one 0.6 s early); those moved 3 to 45 s each way, found
// back to the hundredth 303 times of 304 (once unsure), never a wrong move.
fn fit(f: &Feats, lines: &[timing::Line], len: f64) -> Option<f64> {
    const D: i64 = 6000; // (±60 s, in frames: a music video's intro, say)
    let n = f.on.len();
    let sung: Vec<&timing::Line> = lines.iter().filter(|l| !l.text.is_empty() && l.t.is_finite()).collect();
    let mut at: Vec<f64> = sung.iter().flat_map(|l| l.words.iter().map(|w| w.t)).filter(|t| t.is_finite()).collect();
    if at.len() < 8 {
        at = sung.iter().map(|l| l.t).collect();
    }
    if at.len() < 4 || n < 1000 {
        return None;
    }
    let sm = swells(f);
    let inside = |j: i64| (0..n as i64).contains(&j);
    let at: Vec<i64> = at.iter().map(|t| (t * 100.).round() as i64).collect();
    let score: Vec<f64> = (-D..=D).map(|d| at.iter().map(|p| p + d).filter(|&j| inside(j)).map(|j| sm[j as usize]).sum()).collect();
    let m = score.len() as f64;
    let mean = score.iter().sum::<f64>() / m;
    let sd = (score.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / m).sqrt();
    let (bi, best) = score.iter().copied().enumerate().max_by(|a, b| a.1.total_cmp(&b.1))?;
    let next = score.iter().enumerate().filter(|(i, _)| (*i as i64 - bi as i64).abs() > 40).map(|x| *x.1).fold(f64::NEG_INFINITY, f64::max);
    let by = (bi as i64 - D) as f64 / 100.;
    let (first, last) = (sung.first()?.t, sung.last()?.t);
    (sd > 0. && (best - next) / sd >= 0.8 && first + by >= -0.3 && last + by <= len).then_some(by)
}

// The voice alone of the song as it's listened to (16 kHz): brought to the AI karaoke's 44.1 kHz, its Spleeter run on the
// processor (the sound engine's own: ai.rs), back again. None: it couldn't run, or another song came.
#[cfg(windows)]
fn voice16(pcm: &[f32], nets: &(String, String), stop: &dyn Fn() -> bool) -> Option<Vec<f32>> {
    let mut up = Vec::new();
    super::listen::dsp::Resampler::new(16000, 44100).run(&pcm.iter().chain(&[0.; 64]).map(|&x| [x, x]).collect::<Vec<_>>(), &mut up);
    let l: Vec<f32> = up.iter().map(|x| x[0]).collect();
    let v = netherflow_sound::voice_alone(&nets.0, &nets.1, &l, &l, stop).ok()?;
    let mut down = Vec::new();
    super::listen::dsp::Resampler::new(44100, 16000).run(&v.iter().chain(&[0.; 160]).map(|&x| [x, x]).collect::<Vec<_>>(), &mut down);
    Some(down.iter().map(|x| x[0]).take(pcm.len()).collect())
}

#[cfg(not(windows))]
fn voice16(_: &[f32], _: &(String, String), _: &dyn Fn() -> bool) -> Option<Vec<f32>> {
    None
}

// Where the voice alone comes in (seconds): its band loud — within 20 dB of its loudest (the 95th of a hundred) — for
// 50 ms, after a dip in the 150 ms before to 26 dB under that or lower, 12 dB under where it comes in (a breath between
// rapped lines is seldom silence); the next looked for 300 ms on.
fn entrances(f: &Feats) -> Vec<f64> {
    let mut s = f.e.clone();
    s.sort_by(f32::total_cmp);
    let Some(&top) = s.get(s.len() * 95 / 100) else { return Vec::new() };
    let e = &f.e;
    let (mut out, mut i) = (Vec::new(), 15);
    while i + 5 <= e.len() {
        let lo = e[i - 15..i].iter().copied().fold(f32::INFINITY, f32::min);
        let hi = e[i..i + 5].iter().copied().fold(f32::INFINITY, f32::min);
        if hi > top - 20. && lo <= top - 26. && hi - lo >= 12. {
            out.push(i as f64 / 100.);
            i += 30;
        } else {
            i += 1;
        }
    }
    out
}

// Each line's move onto the voice alone (seconds, + later), or None — they fit, or it can't tell. All lines together
// first: one move plus a steady drift across the song (Silence: +1.05 s at its start, +0.35 by its end), the pair whose
// line starts land best on where the voice comes back (comebacks), every move within ±3 s by 0.02 and drift
// within ±1.5 s by 0.05 tried; taken only when it beats leaving them (moves within 0.1 s) by `CLEAR` of the spread, and
// moves some line 0.15 s or more. Then each line onto its own entrance where one is within 0.12 s of that.
const CLEAR: f64 = 3.;
fn onto_voice(lines: &[timing::Line], f: &Feats) -> Option<Vec<f64>> {
    let at: Vec<f64> = lines.iter().filter(|l| !l.text.is_empty() && l.t.is_finite()).map(|l| l.t).collect();
    if at.len() < 4 || f.on.len() < 1000 {
        return None;
    }
    let sm = comebacks(f);
    let (t0, span) = (at[0], (at[at.len() - 1] - at[0]).max(1.));
    let shift = |a: f64, c: f64, t: f64| a + c * (t - t0) / span;
    let score = |a: f64, c: f64| at.iter().map(|&t| sm.get(((t + shift(a, c, t)) * 100.).round() as usize).copied().unwrap_or(0.)).sum::<f64>();
    let all: Vec<(f64, f64, f64)> = (-150..=150).flat_map(|i| (-30..=30).map(move |k| (i as f64 * 0.02, k as f64 * 0.05))).map(|(a, c)| (score(a, c), a, c)).collect();
    let m = all.len() as f64;
    let mean = all.iter().map(|x| x.0).sum::<f64>() / m;
    let sd = (all.iter().map(|x| (x.0 - mean).powi(2)).sum::<f64>() / m).sqrt();
    let (best, a, c) = all.iter().copied().max_by(|x, y| x.0.total_cmp(&y.0))?;
    let stay = all.iter().filter(|x| x.1.abs() <= 0.1 + 1e-9 && (x.1 + x.2).abs() <= 0.1 + 1e-9).map(|x| x.0).fold(f64::NEG_INFINITY, f64::max);
    let far = shift(a, 0., t0).abs().max(shift(a, c, t0 + span).abs());
    // (and twice as many line starts within 0.1 s of a comeback as leaving them gets, 5 at least)
    let hits = |a: f64, c: f64| at.iter().filter(|&&t| sm.get(((t + shift(a, c, t)) * 100.).round() as usize).is_some_and(|&x| x >= 0.13)).count();
    let (h, h0) = (hits(a, c), (-5..=5).map(|i| hits(i as f64 * 0.02, 0.)).max().unwrap_or(0));
    #[cfg(test)]
    println!("  voice fit: {:+.2} -> {:+.2} | beats staying by {:.2} sd | lines on it {h} (staying {h0})", shift(a, c, t0), shift(a, c, t0 + span), (best - stay) / sd);
    if sd <= 0. || (best - stay) / sd < CLEAR || far < 0.15 || h < 5 || h < 2 * h0 {
        return None;
    }
    let ent = entrances(f);
    // (each line's move only where its own voice shows it — an entrance within 0.12 s of where the fit puts it, or a
    // comeback right there; a line without one moves only between such lines at most 2 away on both sides, else stays:
    // Silence's packed verse, a minute with no comeback in it, had taken the drift drawn from its chorus' clear moves
    // to its last lines', 0.3 to 0.8 s late, 21 Dec)
    let seen: Vec<Option<f64>> = lines
        .iter()
        .map(|l| {
            let t = if l.t.is_finite() { l.t } else { t0 };
            let p = t + shift(a, c, t);
            let k = ent.partition_point(|&e| e < p);
            let e = [k.wrapping_sub(1), k].iter().filter_map(|&j| ent.get(j)).copied().min_by(|x, y| (x - p).abs().total_cmp(&(y - p).abs()));
            let back = sm.get((p * 100.).round() as usize).is_some_and(|&x| x >= 0.13);
            e.filter(|e| (e - p).abs() <= 0.12).or(back.then_some(p)).map(|e| e - t)
        })
        .collect();
    let mut by: Vec<f64> = (0..lines.len())
        .map(|i| {
            if let Some(b) = seen[i] {
                return b;
            }
            let before = (i.saturating_sub(2)..i).rev().find_map(|j| seen[j].map(|b| (j, b)));
            let after = (i + 1..(i + 3).min(lines.len())).find_map(|j| seen[j].map(|b| (j, b)));
            match (before, after) {
                (Some((j, x)), Some((k, y))) if lines[j].t.is_finite() && lines[k].t.is_finite() && lines[i].t.is_finite() && lines[k].t > lines[j].t => x + (y - x) * (lines[i].t - lines[j].t) / (lines[k].t - lines[j].t),
                _ => 0.,
            }
        })
        .collect();
    // (in order still, a tenth apart at least)
    for i in 1..lines.len() {
        if lines[i].t.is_finite() && lines[i - 1].t.is_finite() {
            let min = lines[i - 1].t + by[i - 1] + 0.1;
            if lines[i].t + by[i] < min && lines[i].t >= lines[i - 1].t {
                by[i] = min - lines[i].t;
            }
        }
    }
    Some(by.iter().map(|x| (x * 100.).round() / 100.).collect())
}

// Each line's words (start, end) in the song's seconds, or none (the line left as it was). A line's singing is where its
// voice band is within 18 dB of its loudest, from its start to its end; its words go in order in that time, each as long
// as its syllables' share of it (a word's letters count a little) — as the best way of placing them in order, each start
// drawn to where the sound swells (dynamic programming over every 10 ms). A word's end: where it stops, or the next
// one's start.
fn place(f: &Feats, spans: &[(f64, f64)], words: &[Vec<String>]) -> Vec<Vec<(f64, f64)>> {
    spans.iter().zip(words).map(|(&(a, b), w)| line(f, a, b, w)).collect()
}

fn line(f: &Feats, a: f64, b: f64, words: &[String]) -> Vec<(f64, f64)> {
    let n = words.len();
    let (lo, hi) = (((a * 100.) as usize).saturating_sub(20), ((b * 100.) as usize + 1).min(f.e.len()));
    if n == 0 || hi < lo + 6 * n + 10 {
        return Vec::new();
    }
    let top = f.e[lo..hi].iter().copied().fold(f32::NEG_INFINITY, f32::max);
    // (too quiet to be singing: the track's own silence)
    if top < -60. {
        return Vec::new();
    }
    let on = |t: usize| f.e[t] >= top - 18.;
    let Some(start) = (lo..hi).find(|&t| (0..3).all(|k| t + k < hi && on(t + k))) else { return Vec::new() };
    let Some(end) = (start..hi).rev().find(|&t| t >= 2 && (0..3).all(|k| on(t - k))).map(|t| t + 1) else { return Vec::new() };
    // (the voice's end isn't the sound's: a line is sung in half a second a syllable and a little more at most)
    let end = end.min(start + (50. * words.iter().map(|w| timing::syl_of(w)).sum::<usize>() as f64) as usize + 80);
    if end < start + 6 * n {
        return Vec::new();
    }
    // (a line's last word is the one held: it takes 1.3 times its share, letters 0.8 — tuned on the saved songs, 19 Dec:
    // their words had come out late, more the further into the line; 2.5 times was the saved songs' best (55 % of their words
    // within 0.2 s of the lyrics' own word times, saved_songs_words) but put a line SAID over a tune 0.3 s early, its words
    // squeezed before the held one (tests/spoken.webm, smoke words, 21 Dec). 1.3: the said words back where they're said
    // (0.19 s, as before 19 Dec), the saved songs at 51.5 %, from 48 % before 19 Dec)
    let mut weight: Vec<f64> = words.iter().map(|w| timing::syl_of(w) as f64 + 0.8 * w.chars().count() as f64).collect();
    if let Some(l) = weight.last_mut() {
        *l *= 1.3;
    }
    let all: f64 = weight.iter().sum();
    let span = (end - start) as f64;
    let want: Vec<f64> = weight.iter().map(|w| span * w / all).collect(); // (frames)
    // dp[k][t]: the least cost of words 0..k placed, word k starting at frame start + t
    let (len, big) = (end - start, f32::MAX / 4.);
    let mut dp = vec![vec![big; len]; n];
    let mut from = vec![vec![0u32; len]; n];
    let reward = |t: usize| 2.5 * f.on[t];
    let cost = |d: f64, got: f64| (((got - d) / (0.35 * d + 6.)).powi(2) * 0.5) as f32;
    for t in 0..len.min(40) {
        dp[0][t] = -reward(start + t) + (t as f32 / 40.).powi(2) * 0.5; // (the first word starts about where the singing does)
    }
    for k in 1..n {
        let (min, max) = (6usize, (3. * want[k - 1]) as usize + 30);
        for t in min..len {
            let mut best = (big, 0u32);
            for p in t.saturating_sub(max)..=t - min {
                if dp[k - 1][p] < big {
                    let c = dp[k - 1][p] + cost(want[k - 1], (t - p) as f64);
                    if c < best.0 {
                        best = (c, p as u32);
                    }
                }
            }
            if best.0 < big {
                dp[k][t] = best.0 - reward(start + t);
                from[k][t] = best.1;
            }
        }
    }
    // (the last word's own length, to the singing's end)
    let last = (0..len.saturating_sub(6)).filter(|&t| dp[n - 1][t] < big).map(|t| (t, dp[n - 1][t] + cost(want[n - 1], (len - t) as f64))).min_by(|x, y| x.1.total_cmp(&y.1));
    let Some((mut t, _)) = last else { return Vec::new() };
    let mut starts = vec![0usize; n];
    for k in (0..n).rev() {
        starts[k] = start + t;
        if k > 0 {
            t = from[k][t] as usize;
        }
    }
    (0..n)
        .map(|k| {
            let next = starts.get(k + 1).copied().unwrap_or(end).max(starts[k] + 6);
            // (where it stops: where a gap of 40 ms or more in it starts — a breath before the next word —, else at the next)
            let stop = (starts[k] + 6..next).find(|&t| t + 4 <= next && (0..4).all(|j| !on(t + j))).map_or(next, |t| t + 1).clamp(starts[k] + 6, next);
            (starts[k] as f64 / 100., stop as f64 / 100.)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    // a made-up voice: a tone that swells at each given start (s) and is quiet between the words
    fn voice(words: &[(f64, f64)], total: f64) -> Vec<f32> {
        (0..(total * RATE) as usize)
            .map(|i| {
                let t = i as f64 / RATE;
                let g = words.iter().find(|w| t >= w.0 && t < w.1).map_or(0., |w| ((t - w.0) * 60.).min(1.));
                (g * 0.3 * (2. * std::f64::consts::PI * 700. * t).sin()) as f32 + 0.0001 * ((i * 7919 % 101) as f32 / 101. - 0.5)
            })
            .collect()
    }

    #[test]
    fn words_are_drawn_to_where_the_sound_swells() {
        // (four words sung about as long as their syllables, a breath between each, a late start for the third)
        let truth = [(1., 2.05), (2.25, 3.2), (3.45, 3.95), (4.1, 4.8)];
        let f = Feats::of(&voice(&truth, 7.));
        let w: Vec<String> = ["hello", "there", "my", "friend"].map(String::from).into();
        let t = line(&f, 0.8, 7., &w);
        assert_eq!(t.len(), 4);
        // (the last word is given the line's hold, so its start comes a little early: the saved songs' words came out best so)
        for (k, (got, want)) in t.iter().zip(truth).enumerate() {
            assert!((got.0 - want.0).abs() < if k == 3 { 0.7 } else { 0.12 }, "{t:?} {want:?}");
        }
        assert!(t.windows(2).all(|p| p[0].1 <= p[1].0 + 1e-9));
        assert!((t[1].1 - 3.2).abs() < 0.15, "{:?}", t[1]);
    }

    #[test]
    fn lyrics_off_the_song_are_moved_onto_it() {
        // (forty words sung at uneven times, four to a line; then the same lyrics 2.5 s late, and by their lines alone 1.8 s early)
        let (mut at, mut t) = (Vec::new(), 3.);
        for i in 0..40 {
            let len = 0.3 + (i * 37 % 11) as f64 * 0.04;
            at.push((t, t + len));
            t += len + 0.15 + (i * 53 % 7) as f64 * 0.12 + if i % 4 == 3 { 1.2 } else { 0. };
        }
        let len = t + 3.;
        let f = Feats::of(&voice(&at, len));
        let lines = |by: f64| -> Vec<timing::Line> {
            at.chunks(4).map(|ws| timing::Line { words: ws.iter().map(|w| timing::Word { w: "la".into(), t: w.0 + by, e: w.1 + by }).collect(), ..timing::Line::new(ws[0].0 + by, "la la la la") }).collect()
        };
        let near = |got: Option<f64>, want: f64| got.is_some_and(|b| (b - want).abs() < 0.05);
        assert!(near(fit(&f, &lines(0.), len), 0.), "{:?}", fit(&f, &lines(0.), len));
        assert!(near(fit(&f, &lines(2.5), len), -2.5), "{:?}", fit(&f, &lines(2.5), len));
        let bare: Vec<timing::Line> = lines(-1.8).into_iter().map(|l| timing::Line { words: Vec::new(), ..l }).collect();
        assert!(near(fit(&f, &bare, len), 1.8), "{:?}", fit(&f, &bare, len));
        // nothing to hear: unsure — and a move that would take the lines out of the song isn't one
        assert_eq!(fit(&Feats::of(&vec![0.; (len * RATE) as usize]), &lines(0.), len), None);
        let mut extra = lines(2.5);
        extra.insert(0, timing::Line::new(0.5, "oh")); // (its first line would be sung 2 s before the song starts)
        assert_eq!(fit(&f, &extra, len), None);
    }

    // ponytail: a check on the user's own saved songs (their folder in NF_SAVED), each song's lyrics moved 3 to 45 s each
    // way: run by hand (cargo test --release -- --ignored saved_songs_fit --nocapture) when fit is changed
    #[test]
    #[ignore]
    fn saved_songs_fit() {
        let dir = std::env::var("NF_SAVED").expect("NF_SAVED: the saved songs' folder");
        let (mut n, mut sure, mut zero, mut found, mut wrong, mut unsure) = (0, 0, 0, 0, 0, 0);
        for e in std::fs::read_dir(&dir).unwrap().flatten() {
            let p = e.path();
            if p.extension().is_none_or(|x| x != "lyrics") {
                continue;
            }
            let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&p).unwrap()).unwrap();
            let s = |k: &str| v[k].as_str().unwrap_or("").to_string();
            let raw = if v["yrc"].as_bool().unwrap_or(false) { timing::merge_timed(timing::parse_yrc(&s("raw"), &s("guide")), &s("guide")) } else { timing::parse_lyrics(&s("raw")) };
            let ls: Vec<timing::Line> = raw.into_iter().filter(|l| l.timed()).collect();
            if ls.iter().filter(|l| !l.text.is_empty()).count() < 4 {
                continue;
            }
            let Ok(pcm) = decode(p.with_extension("webm").to_str().unwrap(), &|| false) else { continue };
            let (f, len) = (Feats::of(&pcm), pcm.len() as f64 / RATE);
            n += 1;
            let b0 = fit(&f, &ls, len);
            println!("{} {b0:?} {}", p.file_stem().unwrap().to_string_lossy(), if ls.iter().any(|l| !l.words.is_empty()) { "words" } else { "lines" });
            let Some(b0) = b0 else { continue };
            sure += 1;
            if b0.abs() > 0.5 {
                continue;
            }
            zero += 1;
            for sh in [-45., -30., -15., -6., -3., 3., 6., 15.] {
                let moved: Vec<timing::Line> = ls.iter().map(|l| timing::Line { t: l.t + sh, words: l.words.iter().map(|w| timing::Word { t: w.t + sh, e: w.e + sh, ..w.clone() }).collect(), ..l.clone() }).collect();
                match fit(&f, &moved, len) {
                    None => unsure += 1,
                    Some(b) if (b - (b0 - sh)).abs() <= 0.3 => found += 1,
                    Some(_) => wrong += 1,
                }
            }
        }
        println!("songs {n} | sure {sure} | at 0 {zero} | moved back: found {found} | wrong {wrong} | unsure {unsure}");
    }

    // ponytail: by hand (NF_SAVED = the saved songs' folder; cargo test --release -- --ignored saved_songs_words --nocapture):
    // each song's lines placed by listening only, against the lyrics' own word times where they have them (Glue Song), else
    // how even and how chained the words come out
    #[test]
    #[ignore]
    fn saved_songs_words() {
        let dir = std::env::var("NF_SAVED").expect("NF_SAVED: the saved songs' folder");
        for e in std::fs::read_dir(&dir).unwrap().flatten() {
            let p = e.path();
            if p.extension().is_none_or(|x| x != "lyrics") {
                continue;
            }
            let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&p).unwrap()).unwrap();
            let s = |k: &str| v[k].as_str().unwrap_or("").to_string();
            let raw = if v["yrc"].as_bool().unwrap_or(false) { timing::merge_timed(timing::parse_yrc(&s("raw"), &s("guide")), &s("guide")) } else { timing::parse_lyrics(&s("raw")) };
            let ls: Vec<timing::Line> = raw.into_iter().filter(|l| l.timed() && !l.text.is_empty()).collect();
            let Ok(pcm) = decode(p.with_extension("webm").to_str().unwrap(), &|| false) else { continue };
            let (f, len) = (Feats::of(&pcm), pcm.len() as f64 / RATE);
            let plain: Vec<timing::Line> = ls.iter().map(|l| timing::Line::new(l.t, l.text.as_str())).collect();
            let ws: Vec<Vec<String>> = ls.iter().map(|l| l.text.split(' ').map(String::from).collect()).collect();
            let t = place(&f, &spans(&plain, len), &ws);
            let (mut errs, mut heard, mut chained, mut all, mut durs) = (Vec::new(), 0, 0, 0, Vec::new());
            for ((l, r), w) in ls.iter().zip(&t).zip(&ws) {
                if r.is_empty() {
                    continue;
                }
                heard += 1;
                for (i, x) in r.iter().enumerate() {
                    all += 1;
                    durs.push(x.1 - x.0);
                    chained += r.get(i + 1).is_some_and(|n| (n.0 - x.1).abs() < 0.015) as usize;
                    if l.words.len() == w.len() {
                        errs.push(x.0 - l.words[i].t);
                    }
                }
            }
            durs.sort_by(f64::total_cmp);
            if durs.is_empty() {
                continue;
            }
            print!("{} | lines {} heard {heard} | words {all} chained {chained} | dur p10 {:.2} p50 {:.2} p90 {:.2}", p.file_stem().unwrap().to_string_lossy(), ls.len(), durs[durs.len() / 10], durs[durs.len() / 2], durs[durs.len() * 9 / 10]);
            if !errs.is_empty() {
                let mut a: Vec<f64> = errs.iter().map(|e| e.abs()).collect();
                a.sort_by(f64::total_cmp);
                println!(" | vs the lyrics' own: median {:.3} p80 {:.3} within 0.2: {}/{} | mean {:+.3}", a[a.len() / 2], a[a.len() * 4 / 5], a.iter().filter(|e| **e <= 0.2).count(), a.len(), errs.iter().sum::<f64>() / errs.len() as f64);
            } else {
                println!();
            }
        }
    }

    #[test]
    fn lines_go_onto_where_the_voice_comes_in() {
        // (Silence's case: lines 1.0 s early at the start, 0.35 s by the end — 40 lines over two minutes, each a voice
        // swelling in over a quiet one, never silent)
        let truth: Vec<f64> = (0..40).map(|i| 2. + i as f64 * 3. + (i * 37 % 11) as f64 * 0.05).collect();
        let mut pcm: Vec<f32> = (0..16000 * 125).map(|i| 0.02 * (i as f32 * 0.39).sin()).collect();
        for t in &truth {
            let a = (t * RATE) as usize;
            for (k, x) in pcm[a..a + 16000 * 2].iter_mut().enumerate() {
                *x += 0.5 * (-(k as f32) / 16000.).exp() * (k as f32 * 2. * std::f32::consts::PI * 900. / 16000.).sin();
            }
        }
        let f = Feats::of(&pcm);
        let early: Vec<timing::Line> = truth.iter().map(|t| timing::Line::new(t - (1.05 - 0.7 * (t - 2.) / 120.), "la la")).collect();
        let by = onto_voice(&early, &f).expect("moved");
        for (i, (l, b)) in early.iter().zip(&by).enumerate() {
            assert!((l.t + b - truth[i]).abs() <= 0.06, "line {i}: {} not {}", l.t + b, truth[i]);
        }
        // (right already, or a voice that tells nothing: left as they were)
        let right: Vec<timing::Line> = truth.iter().map(|t| timing::Line::new(t + 0.03, "la la")).collect();
        assert_eq!(onto_voice(&right, &f), None);
        let flat = Feats::of(&(0..16000 * 125).map(|i| 0.3 * (i as f32 * 0.39).sin()).collect::<Vec<f32>>());
        assert_eq!(onto_voice(&early, &flat), None);
        assert_eq!(onto_voice(&early[..3], &f), None);
    }

    #[test]
    fn packed_rap_lines_go_onto_the_voice_too() {
        // (Silence's packed rap: each line's voice goes on till 120 ms before the next, a syllable every 0.3 s, and dips
        // only 24 dB between lines — never silent)
        let truth: Vec<f64> = (0..40).map(|i| 2. + i as f64 * 3. + (i * 37 % 11) as f64 * 0.05).collect();
        let peak = 0.7f32;
        let pcm: Vec<f32> = (0..16000 * 125)
            .map(|i| {
                let s = i as f64 / RATE;
                let k = truth.partition_point(|&t| t <= s);
                let amp = match k.checked_sub(1) {
                    Some(j) if s < truth.get(j + 1).map_or(truth[j] + 2.9, |n| n - 0.12) => 0.3 + 0.4 * (-((s - truth[j]) % 0.3) / 0.05).exp() as f32,
                    _ => peak * 10f32.powf(-24. / 20.),
                };
                amp * (i as f32 * 2. * std::f32::consts::PI * 900. / 16000.).sin()
            })
            .collect();
        let f = Feats::of(&pcm);
        let early: Vec<timing::Line> = truth.iter().map(|t| timing::Line::new(t - (1.05 - 0.7 * (t - 2.) / 120.), "la la")).collect();
        let by = onto_voice(&early, &f).expect("moved");
        for (i, (l, b)) in early.iter().zip(&by).enumerate() {
            assert!((l.t + b - truth[i]).abs() <= 0.06, "line {i}: {} not {}", l.t + b, truth[i]);
        }
        let right: Vec<timing::Line> = truth.iter().map(|t| timing::Line::new(t + 0.03, "la la")).collect();
        assert_eq!(onto_voice(&right, &f), None);
    }

    // ponytail: by hand (NF_SAVED = a copy of the saved songs' folder, NF_AI = a folder with the AI karaoke's Spleeter;
    // cargo test --release -- --ignored saved_songs_voice --nocapture): each song with timed lyrics, how the whole mix's
    // fit found them, then where the voice alone puts each line, and how long its split took
    #[test]
    #[ignore]
    fn saved_songs_voice() {
        let dir = std::env::var("NF_SAVED").expect("NF_SAVED: the saved songs' folder");
        let ai = std::path::PathBuf::from(std::env::var("NF_AI").expect("NF_AI: Spleeter's folder"));
        let nets = (ai.join("spleeter-vocals.int8.onnx").to_string_lossy().into_owned(), ai.join("spleeter-accompaniment.int8.onnx").to_string_lossy().into_owned());
        let only = std::env::var("NF_ONLY").unwrap_or_default();
        let max: usize = std::env::var("NF_MAX").ok().and_then(|x| x.parse().ok()).unwrap_or(usize::MAX);
        let mut done = 0;
        for e in std::fs::read_dir(&dir).unwrap().flatten() {
            let p = e.path();
            if p.extension().is_none_or(|x| x != "lyrics") || !only.split(',').any(|o| p.to_string_lossy().contains(o)) {
                continue;
            }
            let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&p).unwrap()).unwrap();
            let s = |k: &str| v[k].as_str().unwrap_or("").to_string();
            let raw = if v["yrc"].as_bool().unwrap_or(false) { timing::merge_timed(timing::parse_yrc(&s("raw"), &s("guide")), &s("guide")) } else { timing::parse_lyrics(&s("raw")) };
            let ls: Vec<timing::Line> = raw.into_iter().filter(|l| l.timed()).collect();
            if ls.iter().filter(|l| !l.text.is_empty()).count() < 4 {
                continue;
            }
            let Ok(pcm) = decode(p.with_extension("webm").to_str().unwrap(), &|| false) else { continue };
            done += 1;
            if done > max {
                break;
            }
            let (f, len) = (Feats::of(&pcm), pcm.len() as f64 / RATE);
            let b0 = fit(&f, &ls, len);
            let t0 = std::time::Instant::now();
            // (the voice kept beside, NF_CACHE: split once)
            let cache = std::env::var("NF_CACHE").ok().map(|c| std::path::Path::new(&c).join(p.with_extension("v16").file_name().unwrap()));
            let voice = match cache.as_ref().and_then(|c| std::fs::read(c).ok()) {
                Some(b) => b.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect(),
                None => {
                    let v = voice16(&pcm, &nets, &|| false).expect("no voice");
                    if let Some(c) = &cache {
                        std::fs::write(c, v.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<u8>>()).unwrap();
                    }
                    v
                }
            };
            let split = t0.elapsed().as_secs_f64();
            let ent = entrances(&Feats::of(&voice));
            println!("{}", p.file_stem().unwrap().to_string_lossy());
            let by = onto_voice(&ls, &Feats::of(&voice));
            if std::env::var("NF_DUMP").is_ok() {
                println!("BY {:?}", by);
            }
            if std::env::var("NF_DUMP").is_ok() {
                println!("lines {:?}\nent {:?}", ls.iter().filter(|l| !l.text.is_empty()).map(|l| l.t).collect::<Vec<_>>(), ent);
            }
            // (how far each line start is from its nearest entrance, before and after: the median of the nearest 60 %)
            let off = |add: &dyn Fn(usize) -> f64| {
                let mut d: Vec<f64> = ls.iter().enumerate().filter(|(_, l)| !l.text.is_empty()).map(|(i, l)| ent.iter().map(|e| e - l.t - add(i)).min_by(|a, b| a.abs().total_cmp(&b.abs())).unwrap_or(9.)).collect();
                d.sort_by(|a, b| a.abs().total_cmp(&b.abs()));
                d.truncate(d.len() * 6 / 10);
                d.sort_by(f64::total_cmp);
                d[d.len() / 2]
            };
            let after = by.as_ref().map(|b| off(&|i| b[i]));
            println!("{} | {} lines {} | mix fit {b0:?} | split {split:.1} s ({len:.0} s song) | entrances {} | before {:+.2} | {}", p.file_stem().unwrap().to_string_lossy(), ls.len(), if ls.iter().any(|l| !l.words.is_empty()) { "words" } else { "lines" }, ent.len(), off(&|_| 0.), match (&by, after) {
                (Some(b), Some(a)) => format!("MOVED {:+.2}..{:+.2} | after {a:+.2}", b.first().unwrap(), b.last().unwrap()),
                _ => "left".into(),
            });
        }
    }

    #[test]
    fn a_silent_line_is_left_as_it_was() {
        let f = Feats::of(&vec![0.; 16000 * 5]);
        assert!(line(&f, 0., 5., &["a".to_string(), "b".to_string()]).is_empty());
    }

    #[test]
    fn lines_have_spans() {
        let ls = [timing::Line::new(1., "a"), timing::Line::new(30., "b")];
        assert_eq!(spans(&ls, 100.), vec![(1., 16.), (30., 45.)]);
    }

    // (tuning, by hand: the test song's sound as raw 16 kHz mono floats in WORDS_PCM — ffmpeg -i tests/spoken.webm -ac 1 -ar 16000 -f f32le —
    // against where its words are really said: tests/spoken-words.txt)
    #[test]
    #[ignore]
    fn tune_on_the_test_song() {
        let raw = std::fs::read(std::env::var("WORDS_PCM").unwrap()).unwrap();
        let pcm: Vec<f32> = raw.chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect();
        let (lines, words): (Vec<(f64, String)>, Vec<f64>) = (
            std::fs::read_to_string("tests/spoken.txt").unwrap().lines().filter_map(|l| l.split_once('\t')).map(|(t, x)| (t.parse::<f64>().unwrap() - 0.1, x.to_string())).collect(),
            std::fs::read_to_string("tests/spoken-words.txt").unwrap().lines().filter_map(|l| l.split('\t').next()?.parse().ok()).collect(),
        );
        let ls: Vec<timing::Line> = lines.iter().map(|(t, x)| timing::Line::new(*t, x.as_str())).collect();
        let ws: Vec<Vec<String>> = lines.iter().map(|l| l.1.split(' ').map(String::from).collect()).collect();
        let f = Feats::of(&pcm);
        let mut o = f.on.clone();
        o.sort_by(f32::total_cmp);
        println!("on: p50 {:.3} p90 {:.3} p99 {:.3} max {:.3}", o[o.len() / 2], o[o.len() * 9 / 10], o[o.len() * 99 / 100], o[o.len() - 1]);
        let t = place(&f, &spans(&ls, 50.), &ws);
        let (mut errs, mut k) = (Vec::new(), 0);
        for (li, r) in t.iter().enumerate() {
            for (i, w) in r.iter().enumerate() {
                errs.push((w.0 - words[k + i]).abs());
                if li < 3 { println!("  {} got {:.2} true {:.2}", ws[li][i], w.0, words[k + i]); }
            }
            k += ws[li].len();
        }
        errs.sort_by(f64::total_cmp);
        println!("timed {} | median {:.3} | p80 {:.3} | within 0.2: {}", errs.len(), errs[errs.len() / 2], errs[errs.len() * 4 / 5], errs.iter().filter(|e| **e <= 0.2).count());
    }
}
