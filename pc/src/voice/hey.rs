// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// "Hey NetherFlow" (Settings › Hey NetherFlow, with the voice pack): the desktop helper's hey.rs, moved in. The
// microphone through Windows' own voice
// capture filter (the Voice Capture DSP: its echo cancelling takes out all this computer plays — the app's own music too
// — with noise suppression and level) — or, should that give nothing, as Windows shares it —, cut into what's said
// (mic.rs), and only speech to the voice pack's Moonshine (moonshine.rs); what it heard told to the app (voice.rs), which does
// the rest ("Hey NetherFlow" or not, the chime, the command). Nothing's kept: the sound's let go once it's been heard.
// `wav`: the tests' recording in place of the mic, at its own pace.
use super::mic::{Cutter, Source, PIECE};
use super::{HeyMsg, Job, Msg, Say};
use std::mem::{size_of, ManuallyDrop};
use std::sync::{mpsc, OnceLock};
use std::time::{Duration, Instant};
use windows::core::{Interface, GUID, PCWSTR};
use windows::Win32::Foundation::PROPERTYKEY;
use windows::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_FLAGS, SND_MEMORY, SND_NODEFAULT, WAVEFORMATEX};
use windows::Win32::Media::DxMediaObjects::*;
use windows::Win32::Media::MediaFoundation::{IMFMediaBuffer, MFCreateLegacyMediaBufferOnMFMediaBuffer, MFCreateMemoryBuffer};
use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
use windows::Win32::System::Com::*;
use windows::Win32::System::Variant::{VARENUM, VT_BOOL, VT_I4};
use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;

// ---- the microphone, through Windows' voice capture filter in its own mode (it opens the default mic, and the default
// speakers' sound as what to take out)
struct Dsp {
    dmo: IMediaObject,
    buf: IMFMediaBuffer,
    mbuf: IMediaBuffer,
}

const CLSID_CWMAUDIOAEC: GUID = GUID::from_u128(0x745057c7_f353_4f2d_a7ee_58434477730e);
const MEDIATYPE_AUDIO: GUID = GUID::from_u128(0x73647561_0000_0010_8000_00aa00389b71);
const MEDIASUBTYPE_PCM: GUID = GUID::from_u128(0x00000001_0000_0010_8000_00aa00389b71);
const FORMAT_WAVEFORMATEX: GUID = GUID::from_u128(0x05589f81_c356_11ce_bf01_00aa0055595a);
// (its settings: MFPKEY_WMAAECMA_*, from 2 — system mode, source mode, devices, feature mode, …, noise suppression, AGC)
fn key(pid: u32) -> PROPERTYKEY {
    PROPERTYKEY { fmtid: GUID::from_u128(0x6f52c567_0360_4bd2_9617_ccbf1421c939), pid }
}
unsafe fn pv(vt: VARENUM, l: i32) -> PROPVARIANT {
    let mut v: PROPVARIANT = std::mem::zeroed();
    let x = &mut *v.Anonymous.Anonymous;
    x.vt = vt;
    if vt == VT_BOOL {
        x.Anonymous.boolVal = windows::Win32::Foundation::VARIANT_BOOL(if l != 0 { -1 } else { 0 });
    } else {
        x.Anonymous.lVal = l;
    }
    v
}

impl Dsp {
    unsafe fn open() -> windows::core::Result<Self> {
        let dmo: IMediaObject = CoCreateInstance(&CLSID_CWMAUDIOAEC, None, CLSCTX_INPROC_SERVER)?;
        let ps: IPropertyStore = dmo.cast()?;
        ps.SetValue(&key(2), &pv(VT_I4, 0))?; // (one channel, its echo cancelled)
        ps.SetValue(&key(3), &pv(VT_BOOL, 1))?; // (its own mode: it opens the devices)
        ps.SetValue(&key(4), &pv(VT_I4, -1))?; // (the default mic and speakers)
        ps.SetValue(&key(5), &pv(VT_BOOL, 1))?; // (its parts set here)
        let _ = ps.SetValue(&key(8), &pv(VT_I4, 1)); // (noise suppression)
        let _ = ps.SetValue(&key(9), &pv(VT_BOOL, 1)); // (its level kept steady, as the page's mic had it)
        let wfx = WAVEFORMATEX { wFormatTag: 1, nChannels: 1, nSamplesPerSec: 16000, nAvgBytesPerSec: 32000, nBlockAlign: 2, wBitsPerSample: 16, cbSize: 0 };
        let mut mt = DMO_MEDIA_TYPE::default();
        MoInitMediaType(&mut mt, size_of::<WAVEFORMATEX>() as u32)?;
        (mt.majortype, mt.subtype, mt.formattype) = (MEDIATYPE_AUDIO, MEDIASUBTYPE_PCM, FORMAT_WAVEFORMATEX);
        (mt.bFixedSizeSamples, mt.lSampleSize) = (true.into(), 2);
        std::ptr::copy_nonoverlapping(&wfx as *const WAVEFORMATEX as *const u8, mt.pbFormat, size_of::<WAVEFORMATEX>());
        let r = dmo.SetOutputType(0, Some(&mt), 0);
        let _ = MoFreeMediaType(&mut mt);
        r?;
        dmo.AllocateStreamingResources()?;
        let buf = MFCreateMemoryBuffer(32000)?; // (a second's room)
        let mbuf = MFCreateLegacyMediaBufferOnMFMediaBuffer(None, &buf, 0)?;
        Ok(Dsp { dmo, buf, mbuf })
    }

    unsafe fn read(&mut self, out: &mut Vec<f32>) -> windows::core::Result<()> {
        loop {
            self.buf.SetCurrentLength(0)?;
            let mut ob = [DMO_OUTPUT_DATA_BUFFER { pBuffer: ManuallyDrop::new(Some(self.mbuf.clone())), dwStatus: 0, rtTimestamp: 0, rtTimelength: 0 }];
            let mut st = 0u32;
            let r = self.dmo.ProcessOutput(0, &mut ob, &mut st);
            let more = ob[0].dwStatus & DMO_OUTPUT_DATA_BUFFERF_INCOMPLETE.0 as u32 != 0;
            ManuallyDrop::drop(&mut ob[0].pBuffer);
            r?;
            let (mut p, mut n) = (std::ptr::null_mut(), 0u32);
            self.buf.Lock(&mut p, None, Some(&mut n))?;
            out.extend(std::slice::from_raw_parts(p as *const i16, n as usize / 2).iter().map(|&s| s as f32 / 32768.));
            self.buf.Unlock()?;
            if !more {
                return Ok(());
            }
        }
    }
}

impl Drop for Dsp {
    fn drop(&mut self) {
        unsafe {
            let _ = self.dmo.FreeStreamingResources(); // (the mic let go)
        }
    }
}

type Reply = mpsc::Receiver<Result<String, String>>;

// what was said, to the voice pack's Whisper (listening for "Hey NetherFlow": anything else given up early)
fn ask(w: &mpsc::Sender<Job>, pcm: Vec<f32>, words: &[String], armed: bool) -> Reply {
    let (reply, r) = mpsc::channel();
    let _ = w.send(Job::Ask { pcm, names: words.to_vec(), wake: !armed, reply });
    r
}

/// Listening for "Hey NetherFlow" (the commands and the library's names as hints) till what's given back is dropped —
/// the mic let go then. Each thing said, heard: HeyHeard.
pub fn start(words: Vec<String>, wav: String, w: mpsc::Sender<Job>, say: Say) -> mpsc::Sender<HeyMsg> {
    let (tx, rx) = mpsc::channel::<HeyMsg>();
    std::thread::spawn(move || {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        // (the filter; without it, or once it gives nothing — it wants the speakers in use —, the mic as it is)
        let mut filter = if wav.is_empty() { unsafe { Dsp::open() }.map_err(|e| eprintln!("voice capture filter: {e}")).ok() } else { None };
        let mut plain = None;
        if filter.is_none() {
            match Source::open(&wav) {
                Ok(s) => plain = Some(s),
                Err(why) => return say(Msg::HeyOff(why.into())),
            }
        }
        say(Msg::HeyOn);
        let (mut armed, mut hold) = (false, false);
        let (mut cut, mut piece) = (Cutter::new(9, 0.006), Vec::new());
        let (mut guess, mut busy): (Option<(bool, Reply)>, Option<(bool, Reply)>) = (None, None);
        let mut next: Option<Vec<f32>> = None;
        let (mut since, mut sound) = (Instant::now(), false);
        let mut told = Instant::now(); // (when the app was last told what it heard)
        loop {
            loop {
                match rx.try_recv() {
                    Ok(HeyMsg::Arm(a)) => armed = a,
                    Ok(HeyMsg::Hold(h)) => hold = h,
                    Err(mpsc::TryRecvError::Empty) => break,
                    Err(mpsc::TryRecvError::Disconnected) => return, // (turned off)
                }
            }
            let had = piece.len();
            let read = match (&mut plain, &mut filter) {
                (Some(s), _) => s.read(&mut piece),
                (_, Some(d)) => unsafe { d.read(&mut piece) }.map_err(|e| {
                    eprintln!("voice capture filter: {e}");
                    "no microphone"
                }),
                _ => Err("no microphone"),
            };
            // (a mic giving nothing at all, not even a room's hiss: off, said so — the filter: the mic without it first)
            sound |= piece[had..].iter().any(|&v| v != 0.);
            let off = read.err().or((!sound && since.elapsed() > Duration::from_secs(4)).then_some("silent"));
            if let Some(why) = off {
                if filter.take().is_none() {
                    return say(Msg::HeyOff(why.into()));
                }
                match Source::open("") {
                    Ok(s) => (plain, since, cut) = (Some(s), Instant::now(), Cutter::new(9, 0.006)),
                    Err(why) => return say(Msg::HeyOff(why.into())),
                }
            }
            while piece.len() >= PIECE {
                let x: Vec<f32> = piece.drain(..PIECE).collect();
                if hold {
                    continue; // (the mic tapped: that's listening)
                }
                cut.over = if armed { 11 } else { 9 }; // (0.55 s; what you want, after the chime, 0.7 s: time to think of a name)
                let pcm = cut.feed(x);
                if armed {
                    say(Msg::Level(cut.level));
                }
                // (a third of a second's pause: what's been said worked out now, while it waits to be sure it's over — the
                // words ready ~0.2 s sooner; someone speaking on, and the guess is thrown away)
                if pcm.is_none() && !cut.waiting() && cut.quiet == 5 {
                    guess = Some((armed, ask(&w, cut.rest(), &words, armed)));
                } else if !cut.waiting() && cut.quiet == 0 {
                    guess = None;
                }
                if let Some(p) = pcm {
                    let g = guess.take().filter(|g| g.0 == armed);
                    if busy.is_some() || next.is_some() {
                        next = Some(p); // (one at a time; the latest said meanwhile next)
                    } else {
                        busy = Some(g.unwrap_or_else(|| (armed, ask(&w, p, &words, armed))));
                    }
                }
            }
            if let Some((a, r)) = &busy {
                match r.try_recv() {
                    Ok(v) => {
                        let (text, failed) = match v {
                            Ok(t) => (t, false),
                            Err(_) => (String::new(), true),
                        };
                        say(Msg::HeyHeard(text, *a, failed));
                        (busy, told) = (None, Instant::now());
                    }
                    Err(mpsc::TryRecvError::Disconnected) => busy = None,
                    Err(_) => {}
                }
            }
            // (said meanwhile: once the app's had a moment to say whether it was called — Arm)
            if busy.is_none() && told.elapsed() > Duration::from_millis(300) {
                busy = next.take().map(|p| (armed, ask(&w, p, &words, armed)));
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    });
    tx
}

/// Its chime (the page's): two soft notes, up — 880 Hz, then 1318.5 a tenth of a second on, each rising in 15 ms to a
/// tenth and dying away over 0.4 s. Played by Windows, beside the app's own sound.
pub fn chime() {
    static WAV: OnceLock<Vec<u8>> = OnceLock::new();
    let wav = WAV.get_or_init(|| {
        const RATE: u32 = 22050;
        let mut pcm = vec![0f32; RATE as usize * 55 / 100];
        for (f, at) in [(880f32, 0f32), (1318.5, 0.1)] {
            for (i, v) in pcm.iter_mut().enumerate() {
                let t = i as f32 / RATE as f32 - at;
                if !(0. ..0.45).contains(&t) {
                    continue;
                }
                let g = if t < 0.015 { 0.1 * t / 0.015 } else { 0.1 * 0.01f32.powf(((t - 0.015) / 0.385).min(1.)) };
                *v += g * (std::f32::consts::TAU * f * t).sin();
            }
        }
        let data: Vec<u8> = pcm.iter().flat_map(|v| ((v * 32767.) as i16).to_le_bytes()).collect();
        let n = data.len() as u32;
        [&b"RIFF"[..], &(36 + n).to_le_bytes(), b"WAVEfmt ", &16u32.to_le_bytes(), &1u16.to_le_bytes(), &1u16.to_le_bytes(), &RATE.to_le_bytes(), &(RATE * 2).to_le_bytes(), &2u16.to_le_bytes(), &16u16.to_le_bytes(), b"data", &n.to_le_bytes(), &data].concat()
    });
    unsafe {
        let _ = PlaySoundW(PCWSTR(wav.as_ptr() as *const u16), None, SND_FLAGS(SND_MEMORY.0 | SND_ASYNC.0 | SND_NODEFAULT.0));
    }
}
