// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// A story's video, by Windows' own Media Foundation (as the sound engine reads songs): the song's seconds read and
// decoded — a file, or the app's own door to a stream —, the clip written with Windows' H.264 and AAC encoders into an
// MP4, and its pictures read back (the tests' checks: the first is the one drawn, a moving background moves).
use std::path::Path;
use windows::core::{GUID, HSTRING, PCWSTR};
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::StructuredStorage::{PROPVARIANT, PROPVARIANT_0, PROPVARIANT_0_0, PROPVARIANT_0_0_0};
use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
use windows::Win32::System::Variant::VT_I8;

fn e(x: windows::core::Error) -> String {
    x.message().to_string()
}

/// Media Foundation started on this thread (COM too), and stopped when it's dropped.
pub struct On;

impl On {
    pub fn start() -> Result<On, String> {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            MFStartup(0x0002_0070, 0).map_err(e)?; // (MF_VERSION, the whole of it)
        }
        Ok(On)
    }
}

impl Drop for On {
    fn drop(&mut self) {
        unsafe {
            let _ = MFShutdown();
        }
    }
}

/// `secs` seconds of a song from `from` seconds into it (a file's path, or an address), stereo floats at its own rate,
/// silence after its end; `got` told how much is in (0…1), `stop` asked as it goes.
pub fn sound(url: &str, from: f64, secs: f64, got: &dyn Fn(f32), stop: &dyn Fn() -> bool) -> Result<(u32, Vec<[f32; 2]>), String> {
    unsafe {
        let h = HSTRING::from(url);
        let r = MFCreateSourceReaderFromURL(PCWSTR(h.as_ptr()), None::<&IMFAttributes>).map_err(e)?;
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
        if from > 0. {
            let pv = PROPVARIANT {
                Anonymous: PROPVARIANT_0 {
                    Anonymous: std::mem::ManuallyDrop::new(PROPVARIANT_0_0 { vt: VT_I8, wReserved1: 0, wReserved2: 0, wReserved3: 0, Anonymous: PROPVARIANT_0_0_0 { hVal: (from * 1e7) as i64 } }),
                },
            };
            r.SetCurrentPosition(&GUID::zeroed(), &pv).map_err(e)?;
        }
        let n = (secs * rate as f64) as usize;
        let mut out: Vec<[f32; 2]> = Vec::with_capacity(n);
        while out.len() < n {
            if stop() {
                return Err("cancelled".into());
            }
            let (mut flags, mut ts) = (0u32, 0i64);
            let mut s: Option<IMFSample> = None;
            r.ReadSample(first, 0, None, Some(&mut flags), Some(&mut ts), Some(&mut s)).map_err(e)?;
            if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 {
                break;
            }
            let Some(s) = s else { continue };
            let buf = s.ConvertToContiguousBuffer().map_err(e)?;
            let (mut p, mut len) = (std::ptr::null_mut(), 0u32);
            buf.Lock(&mut p, None, Some(&mut len)).map_err(e)?;
            let f = std::slice::from_raw_parts(p as *const f32, len as usize / 4);
            let mut fr: Vec<[f32; 2]> = f.chunks_exact(ch).map(|c| [c[0], if ch > 1 { c[1] } else { c[0] }]).collect();
            buf.Unlock().map_err(e)?;
            // (after the seek: what's before `from` dropped — the decoder starts at the packet before it)
            let t0 = ts as f64 / 1e7;
            if from > t0 {
                fr.drain(..(((from - t0) * rate as f64) as usize).min(fr.len()));
            }
            out.extend(fr);
            got((out.len() as f32 / n.max(1) as f32).min(1.));
        }
        out.resize(n, [0.; 2]);
        Ok((rate, out))
    }
}

// (a sample of `bytes`, at `t` for `d`, in tenths of a microsecond)
unsafe fn sample(bytes: &[u8], t: i64, d: i64) -> Result<IMFSample, String> {
    let b = MFCreateMemoryBuffer(bytes.len() as u32).map_err(e)?;
    let mut p = std::ptr::null_mut();
    b.Lock(&mut p, None, None).map_err(e)?;
    std::ptr::copy_nonoverlapping(bytes.as_ptr(), p, bytes.len());
    b.Unlock().map_err(e)?;
    b.SetCurrentLength(bytes.len() as u32).map_err(e)?;
    let s = MFCreateSample().map_err(e)?;
    s.AddBuffer(&b).map_err(e)?;
    s.SetSampleTime(t).map_err(e)?;
    s.SetSampleDuration(d).map_err(e)?;
    Ok(s)
}

// (a media type: its kind and subtype, then its numbers)
unsafe fn kind(major: &GUID, sub: &GUID, n32: &[(&GUID, u32)], n64: &[(&GUID, u64)]) -> Result<IMFMediaType, String> {
    let t = MFCreateMediaType().map_err(e)?;
    t.SetGUID(&MF_MT_MAJOR_TYPE, major).map_err(e)?;
    t.SetGUID(&MF_MT_SUBTYPE, sub).map_err(e)?;
    for (k, v) in n32 {
        t.SetUINT32(*k, *v).map_err(e)?;
    }
    for (k, v) in n64 {
        t.SetUINT64(*k, *v).map_err(e)?;
    }
    Ok(t)
}

// (the file's writer and its two streams, set up and begun: `hw` with the graphics card's encoder allowed)
fn writer(path: &Path, w: u32, h: u32, fps: u32, bits: u32, rate: u32, hw: bool) -> Result<(IMFSinkWriter, u32, u32), String> {
    unsafe {
        let mut attrs: Option<IMFAttributes> = None;
        MFCreateAttributes(&mut attrs, 1).map_err(e)?;
        let attrs = attrs.ok_or("no attributes")?;
        attrs.SetUINT32(&MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, hw as u32).map_err(e)?;
        let hp = HSTRING::from(path.to_string_lossy().as_ref());
        let sw = MFCreateSinkWriterFromURL(PCWSTR(hp.as_ptr()), None::<&IMFByteStream>, &attrs).map_err(e)?;
        let (size, per) = (((w as u64) << 32) | h as u64, ((fps as u64) << 32) | 1);
        let pic = [(&MF_MT_FRAME_SIZE, size), (&MF_MT_FRAME_RATE, per), (&MF_MT_PIXEL_ASPECT_RATIO, (1 << 32) | 1)];
        let prog = MFVideoInterlace_Progressive.0 as u32;
        let v = sw.AddStream(&kind(&MFMediaType_Video, &MFVideoFormat_H264, &[(&MF_MT_AVG_BITRATE, bits), (&MF_MT_INTERLACE_MODE, prog)], &pic)?).map_err(e)?;
        let vin = kind(&MFMediaType_Video, &MFVideoFormat_RGB32, &[(&MF_MT_INTERLACE_MODE, prog), (&MF_MT_DEFAULT_STRIDE, w * 4)], &pic)?;
        sw.SetInputMediaType(v, &vin, None::<&IMFAttributes>).map_err(e)?;
        let a = sw.AddStream(&kind(&MFMediaType_Audio, &MFAudioFormat_AAC, &[(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16), (&MF_MT_AUDIO_SAMPLES_PER_SECOND, rate), (&MF_MT_AUDIO_NUM_CHANNELS, 2), (&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, 20_000)], &[])?).map_err(e)?;
        let ain = kind(&MFMediaType_Audio, &MFAudioFormat_PCM, &[(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16), (&MF_MT_AUDIO_SAMPLES_PER_SECOND, rate), (&MF_MT_AUDIO_NUM_CHANNELS, 2), (&MF_MT_AUDIO_BLOCK_ALIGNMENT, 4), (&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, rate * 4)], &[])?;
        sw.SetInputMediaType(a, &ain, None::<&IMFAttributes>).map_err(e)?;
        sw.BeginWriting().map_err(e)?;
        Ok((sw, v, a))
    }
}

/// The clip written to `path`: `n` pictures, w × h, `fps` a second (BGRA rows from the top, from `frame` — None: it's
/// been stopped), and the sound under them (stereo at `rate`) — H.264 at `bits` a second and AAC at 160 kbit/s in an
/// MP4, as the page's MediaRecorder is asked for. The graphics card's own H.264 encoder where the PC has one (far
/// faster, the same bits a second), else Windows' own.
#[allow(clippy::too_many_arguments)]
pub fn encode(path: &Path, w: u32, h: u32, fps: u32, bits: u32, n: usize, frame: &mut dyn FnMut(usize) -> Option<Vec<u8>>, rate: u32, pcm: &[[f32; 2]]) -> Result<(), String> {
    let tick = |i: usize, per: usize| (i as u64 * 10_000_000 / per as u64) as i64;
    let first = frame(0).ok_or("cancelled")?;
    // (the first picture written as it's set up: a graphics card's encoder can take its setup, then refuse the first
    // picture — busy with another program's recording, say —, and Windows' own takes over)
    let open = |hw| -> Result<(IMFSinkWriter, u32, u32), String> {
        let (sw, v, a) = writer(path, w, h, fps, bits, rate, hw)?;
        match unsafe { sw.WriteSample(v, &sample(&first, 0, tick(1, fps as usize))?) } {
            Ok(()) => Ok((sw, v, a)),
            Err(x) => {
                let _ = unsafe { sw.Finalize() }; // (its file let go, to be written afresh)
                Err(e(x))
            }
        }
    };
    let (sw, v, a) = open(true).or_else(|_| open(false))?;
    unsafe {
        let mut heard = 0;
        let mut put = || -> Result<(), String> {
            for i in 0..n {
                if i > 0 {
                    let px = frame(i).ok_or("cancelled")?;
                    sw.WriteSample(v, &sample(&px, tick(i, fps as usize), tick(i + 1, fps as usize) - tick(i, fps as usize))?).map_err(e)?;
                }
                // (the sound up to this picture's end, beside it)
                let to = ((i + 1) * rate as usize / fps as usize).min(pcm.len());
                if to > heard {
                    let bytes: Vec<u8> = pcm[heard..to].iter().flat_map(|f| f.iter().flat_map(|s| ((s.clamp(-1., 1.) * 32767.).round() as i16).to_le_bytes())).collect();
                    sw.WriteSample(a, &sample(&bytes, tick(heard, rate as usize), tick(to, rate as usize) - tick(heard, rate as usize))?).map_err(e)?;
                    heard = to;
                }
            }
            Ok(())
        };
        let r = put();
        // (stopped or failed part-way: the file finished all the same — else Windows keeps it open, and it can't be
        // thrown away)
        let done = sw.Finalize().map_err(e);
        r.and(done)
    }
}

/// A clip read back: its size, its length in seconds, its pictures a second, and its pictures at each of `at` (seconds:
/// the first at or after each) as BGRA rows as they came out (from the top or the foot: the caller tries both).
pub fn frames(path: &Path, at: &[f64]) -> Result<(u32, u32, f64, f64, Vec<Vec<u8>>), String> {
    unsafe {
        let mut attrs: Option<IMFAttributes> = None;
        MFCreateAttributes(&mut attrs, 1).map_err(e)?;
        let attrs = attrs.ok_or("no attributes")?;
        attrs.SetUINT32(&MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, 1).map_err(e)?;
        let hp = HSTRING::from(path.to_string_lossy().as_ref());
        let r = MFCreateSourceReaderFromURL(PCWSTR(hp.as_ptr()), &attrs).map_err(e)?;
        let v = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
        r.SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS.0 as u32, false).map_err(e)?;
        r.SetStreamSelection(v, true).map_err(e)?;
        r.SetCurrentMediaType(v, None, &kind(&MFMediaType_Video, &MFVideoFormat_RGB32, &[], &[])?).map_err(e)?;
        let mt = r.GetCurrentMediaType(v).map_err(e)?;
        let size = mt.GetUINT64(&MF_MT_FRAME_SIZE).map_err(e)?;
        let per = mt.GetUINT64(&MF_MT_FRAME_RATE).unwrap_or(0);
        let fps = (per >> 32) as f64 / (per as u32).max(1) as f64;
        let (w, h) = ((size >> 32) as u32, size as u32);
        // (its rows' length in bytes: below 0, the bottom row first)
        let stride = mt.GetUINT32(&MF_MT_DEFAULT_STRIDE).map_or(w as i32 * 4, |s| s as i32);
        let dur = r.GetPresentationAttribute(MF_SOURCE_READER_MEDIASOURCE.0 as u32, &MF_PD_DURATION).map(|p| p.Anonymous.Anonymous.Anonymous.uhVal as f64 / 1e7).unwrap_or(0.);
        let mut out = Vec::new();
        while out.len() < at.len() {
            let (mut flags, mut ts) = (0u32, 0i64);
            let mut s: Option<IMFSample> = None;
            r.ReadSample(v, 0, None, Some(&mut flags), Some(&mut ts), Some(&mut s)).map_err(e)?;
            if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 {
                break;
            }
            let Some(s) = s else { continue };
            if (ts as f64 / 1e7) + 0.001 < at[out.len()] {
                continue;
            }
            // (its rows: a size not a whole 16 is decoded on a surface that is — 1080 as 1088 — so each row is as long as
            // the buffer says, and the rows past the picture are left out: at the end, or the start when the bottom row
            // comes first)
            let buf = s.ConvertToContiguousBuffer().map_err(e)?;
            let (mut p, mut len) = (std::ptr::null_mut(), 0u32);
            buf.Lock(&mut p, None, Some(&mut len)).map_err(e)?;
            let all = std::slice::from_raw_parts(p, len as usize);
            let up16 = |x: u32| (x as usize).div_ceil(16) * 16;
            let pitch = [stride.unsigned_abs() as usize, w as usize * 4, up16(w) * 4]
                .into_iter()
                .find(|&p| p >= w as usize * 4 && (len as usize == p * h as usize || len as usize == p * up16(h)))
                .unwrap_or(len as usize / h.max(1) as usize);
            let skip = if stride < 0 { (len as usize / pitch).saturating_sub(h as usize) } else { 0 };
            out.push((skip..skip + h as usize).flat_map(|y| all[y * pitch..][..w as usize * 4].iter().copied()).collect());
            buf.Unlock().map_err(e)?;
        }
        if out.is_empty() {
            return Err("no picture in it".into());
        }
        Ok((w, h, dur, fps, out))
    }
}
