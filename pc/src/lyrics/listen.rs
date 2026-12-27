// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// Plain lyrics timed by listening (the current app's lyricsTime, and its helper's lyrics.rs): a song with only plain
// lyrics, played through the app's own door, is heard by the voice pack's Whisper on this computer — told the lines and
// asked only where each starts, 30 s of the song at a time (voice/whisper.rs) —, and its lines timed. Lines it couldn't
// place go between their neighbours; too few placed surely, the lyrics stay plain. Kept for the song under the page's
// own key (netherflow.lt.<the song>), so the next time it's at once. The song's sound never leaves this computer.
use super::{Lyr, Msg};
use crate::App;
use std::sync::atomic::Ordering;
use std::sync::{mpsc, Arc};

const ORDER: &str = "netherflow.ltorder"; // (the songs whose times are kept, oldest first: lyrics_timed)

#[cfg(windows)]
#[path = "../../../sound/src/dsp.rs"]
#[allow(dead_code)]
pub(super) mod dsp; // (the sound engine's own resampler: the song brought to Whisper's rate as the engine brings it to the output's)

/// What it remembers: App.lyrics.listen.
#[derive(Default)]
pub struct State {
    tried: u64,          // (the song start — lyrics.rs's load — whose lyrics were timed, or are being)
    pub(super) timing: Option<u64>, // (…being timed now: that song start)
    log: String,         // (how it went, for the tests' log)
}

/// Whisper's answer, back on the screen's thread (Msg::Timed): for which song start, kept under which key, the lines it
/// was told, each one's start (or why not) and how it went.
pub struct Done {
    load: u64,
    key: String,
    lines: Vec<String>,
    t: Result<Vec<f64>, String>,
    how: String,
}

impl App {
    /// The song playing's whole sound, to listen to (here and words.rs): its stream through the app's own door (not a
    /// 30-second clip), or its own file on this computer — a saved song's, or one of the user's own. Before 15 Dec, the
    /// stream alone: a song played from its download was never timed, its words spread by the song's pace (the user's
    /// SILENCE: "mis matched word to word timing").
    pub(super) fn heard(&self) -> Option<String> {
        if let Some(r) = self.fs.as_ref() {
            return (r.preview.is_none() && r.url.starts_with("http:")).then(|| r.url.clone());
        }
        let t = self.pl.current.as_ref()?;
        Some(t.src.clone()).filter(|s| !s.is_empty() && !s.starts_with("http")).or_else(|| self.saved_file(t).filter(|_| t.ep.is_empty()))
    }

    /// Every frame (voice.rs's tick; keep it quick): the song playing's lyrics, plain and four lines or more, timed once
    /// its stream is here through the app's own door (not a 30-second clip) and the voice pack is — from what was kept
    /// for the song, or by Whisper.
    pub fn lyrics_listen(&mut self) {
        if self.lyrics.listen.tried == self.lyrics.load || !self.voice_pack() {
            return;
        }
        let Some(l) = self.lyrics_own().filter(|l| !l.synced && l.keep).cloned() else { return };
        let Some(url) = self.heard() else { return };
        let (load, lines) = (self.lyrics.load, l.lines.iter().map(|x| x.text.clone()).collect::<Vec<_>>());
        self.lyrics.listen.tried = load;
        self.lyrics.listen.log.clear(); // (a song start's own)
        let Some(cur) = self.pl.current.as_ref().filter(|_| lines.len() >= 4) else { return };
        let key = format!("netherflow.lt.{}", crate::search::song_key(cur));
        let kept: Option<Vec<f64>> = self.store.json(&key).as_array().and_then(|a| a.iter().map(|x| x.as_f64()).collect());
        if let Some(t) = kept.filter(|t| t.len() == lines.len()) {
            self.lyrics.listen.log = "kept".into();
            return self.listen_apply(load, &lines, &t);
        }
        let Some(wh) = self.whisper() else { return };
        self.lyrics.listen.timing = Some(load);
        self.lyrics.listen.log = "timing".into();
        let (now, tx, ctx) = (self.lyrics.now.clone(), self.tx.clone(), self.ctx.clone());
        std::thread::spawn(move || {
            let t0 = std::time::Instant::now();
            let heard = decode(&url, &|| now.load(Ordering::Relaxed) != load).and_then(|pcm| {
                let (reply, r) = mpsc::channel();
                wh.send(crate::voice::Job::Lyrics { pcm, lines: lines.clone(), reply }).map_err(|_| "the voice pack isn't running".to_string())?;
                drop(wh); // (Whisper let go as it would be, once it's done with them)
                r.recv().map_err(|_| "another song's lyrics in their place".to_string())?
            });
            let how = heard.as_ref().map_or(String::new(), |(at, sure)| format!("{sure} of {} placed surely | {:.1} s", at.len(), t0.elapsed().as_secs_f32()));
            let t = heard.and_then(|(at, sure)| place(&at, sure).ok_or_else(|| "Whisper wasn't sure of enough of its lines".to_string()));
            let _ = tx.send(crate::Msg::Lyrics(Msg::Timed(Done { load, key, lines, t, how })));
            ctx.request_repaint();
        });
    }

    // Whisper's answer: kept for the song (whichever plays now), and put to its lyrics if they're still the ones playing
    pub(super) fn lyrics_timed(&mut self, d: Done) {
        if self.lyrics.listen.timing == Some(d.load) {
            self.lyrics.listen.timing = None;
        }
        let now = d.load == self.lyrics.load; // (the log tells of the song playing only)
        match d.t {
            Ok(t) => {
                if now {
                    self.lyrics.listen.log = format!("timed | {} | at {}", d.how, t.iter().map(|x| format!("{x:.2}")).collect::<Vec<_>>().join(" "));
                }
                self.store.set(&d.key, t.clone());
                keep_order(&mut self.store, &d.key);
                self.listen_apply(d.load, &d.lines, &t);
            }
            Err(why) if now => self.lyrics.listen.log = format!("not timed | {why}{}{}", if d.how.is_empty() { "" } else { " | " }, d.how),
            Err(_) => {}
        }
    }

    // the times put to the lyrics, as timed lines (the page's setLines of them) — if it's still the song start they're
    // for, and still those words
    fn listen_apply(&mut self, load: u64, lines: &[String], t: &[f64]) {
        let now = self.t;
        let st = &mut self.lyrics;
        let Some(l) = st.lyr.clone().filter(|l| st.load == load && !l.synced && l.lines.iter().map(|x| &x.text).eq(lines)) else { return };
        let raw: Vec<String> = lines.iter().zip(t).map(|(x, s)| format!("{}{x}", stamp(*s))).collect();
        let mut timed = Lyr::new(&raw.join("\n"), false, "", &l.kind, &l.src, l.note, l.keep, &[]);
        (timed.credit, timed.dur) = (l.credit.clone(), l.dur); // (the status line as it was, as the page's: whose words, the length they were found for)
        let timed = Arc::new(timed);
        st.kept.insert(st.song.clone(), timed.clone());
        super::put(st, timed, now);
    }

    /// The plain sheet's head (lyrics.rs), in the page's words: being timed, or not timed to the song.
    pub(super) fn listen_head(&self) -> &'static str {
        if self.lyrics.listen.timing == Some(self.lyrics.load) {
            "Lyrics | timing them to this song…"
        } else {
            "Lyrics | not timed to this song"
        }
    }

    /// Its line in the tests' log: how the song's lyrics were timed, once they've been tried.
    pub(super) fn listen_log(&self) -> Option<String> {
        let l = &self.lyrics.listen;
        (l.tried == self.lyrics.load && !l.log.is_empty()).then(|| format!("   lyrics listen {}", l.log))
    }
}

// (the newest 500 songs' kept — lines' and words' times —, their keys in the order they were timed: the store has no order
// of its own, and a song's times are timed again if it comes back. Ones kept before this list: left as they are)
pub(super) fn keep_order(store: &mut crate::store::Store, key: &str) {
    let mut order: Vec<serde_json::Value> = store.json(ORDER).as_array().cloned().unwrap_or_default();
    order.retain(|k| k.as_str() != Some(key));
    order.push(key.into());
    for k in order.drain(..order.len().saturating_sub(500)) {
        store.set(k.as_str().unwrap_or(""), serde_json::Value::Null);
    }
    store.set(ORDER, order);
}

// each line's start (s): where Whisper placed it; else between its placed neighbours — before the first placed, 2.5 s a
// line before it, after the last, 2.5 s a line after —; in order, a tenth apart at least; to the hundredth. None when it
// placed under 30 % of them surely: the lyrics stay plain.
fn place(at: &[Option<f32>], sure: usize) -> Option<Vec<f64>> {
    if (sure as f32) < 0.3 * at.len() as f32 {
        return None;
    }
    let known: Vec<(usize, f64)> = at.iter().enumerate().filter_map(|(i, x)| x.map(|x| (i, x as f64))).collect();
    let mut out: Vec<f64> = (0..at.len())
        .map(|i| match (known.iter().rev().find(|(k, _)| *k <= i), known.iter().find(|(k, _)| *k >= i)) {
            (Some(&(a, ta)), Some(&(b, tb))) if a != b => ta + (tb - ta) * (i - a) as f64 / (b - a) as f64,
            (Some(&(_, ta)), Some(_)) => ta,
            (Some(&(a, ta)), None) => ta + 2.5 * (i - a) as f64,
            (None, Some(&(b, tb))) => (tb - 2.5 * (b - i) as f64).max(0.),
            (None, None) => 0.,
        })
        .collect();
    for i in 1..out.len() {
        out[i] = out[i].max(out[i - 1] + 0.1);
    }
    Some(out.iter().map(|x| (x * 100.).round() / 100.).collect())
}

// a time as the page stamps a line with it: [mm:ss.xx]
pub(super) fn stamp(s: f64) -> String {
    let s = s.max(0.);
    format!("[{:02}:{:05.2}]", (s / 60.) as u32, s % 60.)
}

// the song as Whisper hears it — one channel at 16 kHz —, read from the app's own door by Windows' own decoders (as the
// sound engine reads songs) and brought to that rate by the engine's own resampler, on a thread beside it (a third of the
// time, one after the other); given up when another song plays
#[cfg(windows)]
pub(super) fn decode(url: &str, stop: &dyn Fn() -> bool) -> Result<Vec<f32>, String> {
    use windows::Win32::Media::MediaFoundation::*;
    let e = |x: windows::core::Error| x.message().to_string();
    unsafe {
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
        MFStartup(0x0002_0070, 0).map_err(e)?; // (MF_VERSION, the whole of it: stopped again below)
        let all = (|| -> Result<Vec<f32>, String> {
            let r = netherflow_sound::reader(url).map_err(e)?;
            let first = MF_SOURCE_READER_FIRST_AUDIO_STREAM.0 as u32;
            r.SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS.0 as u32, false).map_err(e)?;
            r.SetStreamSelection(first, true).map_err(e)?;
            let mt = MFCreateMediaType().map_err(e)?;
            mt.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio).map_err(e)?;
            mt.SetGUID(&MF_MT_SUBTYPE, &MFAudioFormat_Float).map_err(e)?;
            r.SetCurrentMediaType(first, None, &mt).map_err(e)?;
            let now = r.GetCurrentMediaType(first).map_err(e)?;
            let ch = now.GetUINT32(&MF_MT_AUDIO_NUM_CHANNELS).map_err(e)?.max(1) as usize;
            let rate = now.GetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND).map_err(e)?.max(1);
            let (tx, rx) = mpsc::sync_channel::<Vec<[f32; 2]>>(64); // (so many at most between them: a song unpacked is 100 MB)
            let heard = std::thread::spawn(move || {
                super::words::quiet();
                let (mut rs, mut out, mut fr) = (dsp::Resampler::new(rate, 16000), Vec::new(), Vec::new());
                for frames in rx {
                    rs.run(&frames, &mut fr);
                    out.extend(fr.drain(..).map(|x| (x[0] + x[1]) * 0.5));
                }
                out
            });
            let mut all = 0;
            loop {
                if stop() {
                    return Err("another song since".into());
                }
                let (mut flags, mut s) = (0u32, None::<IMFSample>);
                r.ReadSample(first, 0, None, Some(&mut flags), None, Some(&mut s)).map_err(e)?;
                if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 {
                    break;
                }
                let Some(s) = s else { continue };
                let b = s.ConvertToContiguousBuffer().map_err(e)?;
                let (mut p, mut n) = (std::ptr::null_mut(), 0u32);
                b.Lock(&mut p, None, Some(&mut n)).map_err(e)?;
                let f = std::slice::from_raw_parts(p as *const f32, n as usize / 4);
                let frames: Vec<[f32; 2]> = f.chunks_exact(ch).map(|c| [c[0], c[ch.min(2) - 1]]).collect();
                b.Unlock().map_err(e)?;
                all += frames.len();
                if all > rate as usize * 60 * 20 {
                    return Err("longer than 20 minutes".into());
                }
                let _ = tx.send(frames);
            }
            drop(tx);
            heard.join().map_err(|_| "it couldn't be brought to 16 kHz".to_string())
        })();
        let _ = MFShutdown();
        all
    }
}

// (another system: no voice pack there — never asked)
#[cfg(not(windows))]
pub(super) fn decode(_: &str, _: &dyn Fn() -> bool) -> Result<Vec<f32>, String> {
    Err("no voice pack here".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_lines() {
        // (the current app's own case: between the placed ones, 2.5 s a line before the first and after the last)
        assert_eq!(place(&[None, Some(10.), None, Some(20.), None], 2), Some(vec![7.5, 10., 15., 20., 22.5]));
        // (never before the song's start; always in order, a tenth apart at least)
        assert_eq!(place(&[None, None, Some(1.), Some(0.5), Some(9.)], 3), Some(vec![0., 0.1, 1., 1.1, 9.]));
        // (placed surely: under 30 % — the lyrics stay plain)
        assert_eq!(place(&[Some(1.), Some(2.), Some(3.), Some(4.)], 1), None);
        assert!(place(&[Some(1.), None, None, Some(4.)], 2).is_some());
        // (to the hundredth, as kept)
        assert_eq!(place(&[Some(4.123), Some(8.456)], 2), Some(vec![4.12, 8.46]));
    }

    #[test]
    fn stamps_read_back() {
        assert_eq!(stamp(65.5), "[01:05.50]");
        assert_eq!(stamp(-1.), "[00:00.00]");
        // (the timed lines as the stage reads them: their times as given)
        let raw = [(4.12, "Paper lanterns"), (65.5, "Every window")].map(|(t, x)| format!("{}{x}", stamp(t))).join("\n");
        let read: Vec<(f64, String)> = super::super::timing::parse_lyrics(&raw).into_iter().map(|l| (l.t, l.text)).collect();
        assert_eq!(read, vec![(4.12, "Paper lanterns".to_string()), (65.5, "Every window".to_string())]);
    }
}
