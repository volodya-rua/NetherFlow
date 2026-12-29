// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// Island background's Video (the user's word, 17 Dec: "make it so that i can also add videos for the dynamic island"):
// one of your own, round and round without its sound, under the island — read, decoded and shrunk by Windows' own Media
// Foundation (by the graphics card where it can) on a thread of its own, the newest frame handed over as its time comes:
// the island's frames never wait for one. It takes the place of its picture (win.rs: ground_pic) — one clear frame of
// it, kept as it's chosen, there from the app's start and in its editor —, so it's moved, zoomed, turned and darkened as
// that is.
use super::win;
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant};
use windows::core::{Interface, GUID, HSTRING, PCWSTR};
use windows::Win32::Foundation::HMODULE;
use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_HARDWARE;
use windows::Win32::Graphics::Direct3D11::{D3D11CreateDevice, ID3D11Device, ID3D11DeviceContext, ID3D11Multithread, ID3D11Texture2D, D3D11_CPU_ACCESS_READ, D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_CREATE_DEVICE_VIDEO_SUPPORT, D3D11_MAPPED_SUBRESOURCE, D3D11_MAP_READ, D3D11_SDK_VERSION, D3D11_TEXTURE2D_DESC, D3D11_USAGE_STAGING};
use windows::Win32::Graphics::Dxgi::IDXGIDevice3;
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::StructuredStorage::{PROPVARIANT, PROPVARIANT_0, PROPVARIANT_0_0, PROPVARIANT_0_0_0};
use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
use windows::Win32::System::Variant::VT_I8;

/// A frame as the island draws its picture: its pixels, blue first, a clear pixel all round (win.rs: ground_decode), its
/// own size within; its soft copy, 24 across its longer side; its mean colour.
pub(crate) struct Frame {
    pub px: Vec<u8>,
    pub size: (u32, u32),
    pub soft: Vec<u8>,
    pub soft_size: (u32, u32),
    pub mean: [f32; 3],
}

struct Shared {
    path: String,
    stop: bool,             // (it should stand still: paused.rs)
    asked: Option<Instant>, // (last asked for then)
    still: bool,            // (it stands still, its frame on the island)
    on: bool,               // (its thread's there)
    out: Option<Frame>,
    at: Option<f64>,       // (where in the video the last one handed over is: gone on from there)
    rest: Option<Instant>, // (it couldn't be played: not tried again before)
    said: String,          // (for the log)
}
static S: Mutex<Shared> = Mutex::new(Shared { path: String::new(), stop: false, asked: None, still: false, on: false, out: None, at: None, rest: None, said: String::new() });
static CV: Condvar = Condvar::new();

/// Its next frame asked for, the island drawn with the one before. Its thread begun when there's none: it ends after 20 s
/// unasked (the island hidden, another ground) and goes on from there the next time. `stop`: a pause stops it.
pub(super) fn ask(path: &str, stop: bool) {
    let mut s = S.lock().unwrap();
    if s.path != path {
        *s = Shared { path: path.into(), stop, asked: None, still: false, on: s.on, out: None, at: None, rest: None, said: String::new() };
    }
    if stop && s.still {
        return;
    }
    (s.stop, s.asked, s.still) = (stop, Some(Instant::now()), false);
    CV.notify_all();
    if !s.on && s.rest.is_none_or(|t| Instant::now() > t) {
        s.on = std::thread::Builder::new().name("island video".into()).spawn(run).is_ok();
    }
}

/// The newest frame of this video, when there's one not yet taken.
pub(super) fn take(path: &str) -> Option<Frame> {
    let mut s = S.lock().unwrap();
    if s.path == path { s.out.take() } else { None }
}

/// This video's file let go, should its thread have it open (it's to be removed).
pub(super) fn let_go(path: &str) {
    let mut s = S.lock().unwrap();
    if s.path == path {
        s.path.clear();
        CV.notify_all();
    }
}

/// For the log: where in it the frame showing is, its size, decoded by what — or why it doesn't play.
pub(super) fn log() -> String {
    let s = S.lock().unwrap();
    format!("at {:.2} | {}{}", s.at.unwrap_or(0.), if s.said.is_empty() { "-" } else { &s.said }, if s.on { "" } else { " | no thread" })
}

/// One chosen, kept: played here to its clear frame, copied in beside what the app keeps (over 300 MB: used where it is),
/// that frame a picture beside it. Its file, the picture's, and that frame for the editor.
pub(super) fn keep(src: &Path, dir: &Path, stamp: u128) -> Result<(PathBuf, PathBuf, image::DynamicImage), String> {
    let img = still(&src.to_string_lossy()).map_err(|_| "it couldn't be played")?;
    let name = |ext: &str| dir.join(format!("island-{stamp}.{ext}"));
    let (big, ext) = (std::fs::metadata(src).is_ok_and(|m| m.len() > 300 << 20), src.extension().map_or("mp4".into(), |x| x.to_string_lossy().to_lowercase()));
    let (to, pic) = (if big { src.to_path_buf() } else { name(&ext) }, name("png"));
    let copied = if big { Ok(()) } else { std::fs::copy(src, &to).map(|_| ()).map_err(|e| e.to_string()) };
    if let Err(e) = copied.and_then(|()| img.save_with_format(&pic, image::ImageFormat::Png).map_err(|e| e.to_string())) {
        // (the disk full, say: nothing half kept)
        let _ = std::fs::remove_file(&pic);
        if !big {
            let _ = std::fs::remove_file(&to);
        }
        return Err(format!("it couldn't be kept ({e})"));
    }
    Ok((to, pic, img))
}

// where its clear frame is, and where it starts from: a second in, or the middle of a shorter one (first frames are
// often black)
fn clear_at(dur: f64) -> f64 {
    (0.5 * dur).min(1.)
}

pub(crate) fn still(path: &str) -> Result<image::DynamicImage, String> {
    let _on = On::start()?;
    let go = |gpu: bool| {
        let mut r = Reader::open(path, 1600, gpu)?;
        let from = clear_at(r.dur);
        r.seek(from)?;
        let mut s = None;
        while let Some(x) = r.next()? {
            s = Some(x.2);
            if x.0 + 1e-3 >= from {
                break;
            }
        }
        let f = r.copy(&s.ok_or("no picture in it")?)?;
        let (w, h) = f.size;
        Ok::<_, String>(image::DynamicImage::ImageRgb8(image::RgbImage::from_fn(w, h, |x, y| {
            let i = ((y + 1) * (w + 2) + x + 1) as usize * 4;
            image::Rgb([f.px[i + 2], f.px[i + 1], f.px[i]])
        })))
    };
    go(true).or_else(|_| go(false))
}

fn run() {
    let end = |why: String| {
        let mut s = S.lock().unwrap();
        (s.on, s.out, s.said, s.rest) = (false, None, why, Some(Instant::now() + Duration::from_secs(10)));
    };
    let _on = match On::start() {
        Ok(on) => on,
        Err(e) => return end(e),
    };
    let mut gpu = true;
    loop {
        let path = {
            let mut s = S.lock().unwrap();
            if s.path.is_empty() {
                s.on = false; // (let go, and none asked for since)
                return;
            }
            s.path.clone()
        };
        match play(&path, gpu) {
            Ok(false) => return,
            Ok(true) => gpu = true, // (another one asked for)
            Err(_) if S.lock().unwrap().path != path => gpu = true,
            Err(_) if gpu => gpu = false, // (the card's decoder gave up: the processor's, from there)
            Err(e) => return end(e),
        }
    }
}

// it played, round and round, as long as it's asked for. true: another one's asked for; false: none, its thread ends
fn play(path: &str, gpu: bool) -> Result<bool, String> {
    let mut r = Reader::open(path, 1024, gpu)?;
    let start = {
        let mut s = S.lock().unwrap();
        s.said = format!("{}x{} {}", r.w, r.h, if r.gpu { "card" } else { "plain" });
        s.at.unwrap_or(clear_at(r.dur))
    };
    r.seek(start)?;
    // its own clock (t), a round going on from the one before: a frame's time on it is the video's and `off`
    let (mut t, mut pace, mut last) = (0f64, 1f32, Instant::now());
    let (mut from, mut off, mut join) = (start, None, 0f64);
    // (the frames ahead wait as they were decoded, copied only as their time comes: no copies of them held)
    let (mut ready, mut kept): (VecDeque<(f64, f64, IMFSample)>, f64) = (VecDeque::new(), -1.);
    let (mut shown, mut n): (Option<Instant>, u32) = (None, 0);
    loop {
        let stop = {
            let mut s = S.lock().unwrap();
            if s.path != path {
                return Ok(true);
            }
            let still = pace == 0. && s.stop && shown.is_some();
            if still || shown.is_some_and(|x| s.asked.is_none_or(|a| a < x && a.elapsed().as_secs_f32() > 0.5)) {
                // (standing still, or nobody draws it: nothing decoded till it's asked for)
                s.still = still;
                let (mut s, out) = CV.wait_timeout(s, Duration::from_secs(20)).unwrap();
                if out.timed_out() {
                    (s.on, s.out) = (false, None);
                    return Ok(false);
                }
                last = Instant::now();
                continue;
            }
            s.stop
        };
        let dt = last.elapsed().as_secs_f64();
        last = Instant::now();
        pace = crate::paused::ease(pace, stop, dt.min(0.1) as f32);
        t += dt * pace as f64;
        let mut due = None;
        while ready.front().is_some_and(|f| f.0 <= t) {
            due = ready.pop_front(); // (only the newest whose time has come)
        }
        if let Some((_, at, x)) = due {
            let f = r.copy(&x)?;
            n += 1;
            if let Some(d) = r.dev.as_ref().filter(|_| n == 45) {
                settle(d); // (a second or two in)
            }
            let mut s = S.lock().unwrap();
            if s.path != path {
                return Ok(true);
            }
            (s.at, s.out) = (Some(at), Some(f));
            shown = Some(Instant::now());
            drop(s);
            win::wake();
        }
        if ready.len() >= 2 {
            let wait = (ready[0].0 - t) / pace.max(0.05) as f64;
            std::thread::sleep(Duration::from_secs_f64(wait.clamp(0.001, 0.015)));
            continue;
        }
        match r.next()? {
            Some((at, ..)) if at + 1e-3 < from => {} // (on its way from the key frame before)
            Some((at, dur, s)) => {
                let x = at + *off.get_or_insert(join - at);
                join = x + dur;
                if x < kept + 1. / 70. {
                    continue; // (60 a second at most; a webm has its times in whole ms, 16 apart too)
                }
                if join < t {
                    // (late: not copied, the next one — but the island never left long without one)
                    if shown.is_some_and(|x| x.elapsed().as_secs_f32() < 0.3) {
                        continue;
                    }
                    t = x;
                }
                kept = x;
                ready.push_back((x, at, s));
            }
            None => {
                // (its end: from its start again)
                if off.is_none() && from < 0. {
                    return Err("no picture in it".into());
                }
                (from, off) = (f64::MIN, None);
                r.seek(0.)?;
            }
        }
    }
}

fn e(x: windows::core::Error) -> String {
    x.message().to_string()
}

// Media Foundation started on this thread (COM too), and stopped when it's dropped
pub(crate) struct On;
impl On {
    pub(crate) fn start() -> Result<On, String> {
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

// a video's frames, upright, of square pixels, shrunk: w × h (a story's background reads them too: story/moving.rs)
#[derive(Clone)]
pub(crate) struct Reader {
    r: IMFSourceReader,
    dur: f64,
    pub w: u32,
    pub h: u32,
    fps: f64,
    stride: i32,
    gpu: bool,
    dev: Option<ID3D11Device>, // (the card's, where it decodes: settle)
    // (the card's frames read back through one texture, kept: Lock2D makes its own)
    back: std::rc::Rc<std::cell::RefCell<Option<ID3D11Texture2D>>>,
}
const V: u32 = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;

impl Reader {
    pub(crate) fn open(path: &str, most: u32, gpu: bool) -> Result<Reader, String> {
        unsafe {
            let mut a: Option<IMFAttributes> = None;
            MFCreateAttributes(&mut a, 3).map_err(e)?;
            let a = a.ok_or("no attributes")?;
            a.SetUINT32(&MF_SOURCE_READER_ENABLE_ADVANCED_VIDEO_PROCESSING, 1).map_err(e)?;
            let card = if gpu { card().ok() } else { None };
            if let Some((_, m)) = &card {
                a.SetUINT32(&MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, 1).map_err(e)?;
                a.SetUnknown(&MF_SOURCE_READER_D3D_MANAGER, m).map_err(e)?;
                // (the card's decoder holds no frames back: fewer of its surfaces kept, 16-28 MB less, every frame the
                // same and at its time, B-frames too)
                a.SetUINT32(&MF_LOW_LATENCY, 1).map_err(e)?;
            }
            let name = HSTRING::from(path);
            let r = MFCreateSourceReaderFromURL(PCWSTR(name.as_ptr()), &a).map_err(e)?;
            r.SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS.0 as u32, false).map_err(e)?;
            r.SetStreamSelection(V, true).map_err(e)?;
            let t = r.GetNativeMediaType(V, 0).map_err(e)?;
            let two = |k: &GUID| t.GetUINT64(k).ok().map(|v| ((v >> 32) as u32, v as u32)).filter(|v| v.0 > 0 && v.1 > 0);
            let (mut w, mut h) = two(&MF_MT_FRAME_SIZE).ok_or("a picture with no size")?;
            // (the part of it that shows)
            let mut b = [0u8; std::mem::size_of::<MFVideoArea>()];
            if t.GetBlob(&MF_MT_MINIMUM_DISPLAY_APERTURE, &mut b, None).is_ok() {
                let s = std::ptr::read_unaligned(b.as_ptr() as *const MFVideoArea).Area;
                if s.cx > 0 && s.cy > 0 {
                    (w, h) = (w.min(s.cx as u32), h.min(s.cy as u32));
                }
            }
            let (px, py) = two(&MF_MT_PIXEL_ASPECT_RATIO).map_or((1., 1.), |p| (p.0 as f64, p.1 as f64));
            let (mut fw, mut fh) = (w as f64 * (px / py).max(1.), h as f64 * (py / px).max(1.));
            if matches!(t.GetUINT32(&MF_MT_VIDEO_ROTATION), Ok(90 | 270)) {
                (fw, fh) = (fh, fw); // (a phone's: Windows turns it upright)
            }
            let k = (most as f64 / fw.max(fh)).min(1.);
            let (w, h) = (((fw * k).round() as u32).max(4), ((fh * k).round() as u32).max(4));
            let o = MFCreateMediaType().map_err(e)?;
            o.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video).map_err(e)?;
            o.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_RGB32).map_err(e)?;
            o.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32).map_err(e)?;
            o.SetUINT64(&MF_MT_FRAME_SIZE, (w as u64) << 32 | h as u64).map_err(e)?;
            // (its pixels square but for the size's rounding: said so, or Windows leaves black down an edge for it)
            o.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, ((fw * h as f64).round() as u64) << 32 | (fh * w as f64).round() as u64).map_err(e)?;
            r.SetCurrentMediaType(V, None, &o).map_err(e)?;
            // (each frame as it's kept, and when: Windows' reader has a webm at half its pace, and half its frames were left out for it)
            if let Ok(x) = r.cast::<IMFSourceReaderEx>() {
                let mut m = None;
                for i in 0.. {
                    if x.GetTransformForStream(V, i, None, &mut m).is_err() {
                        break;
                    }
                    let _ = m.take().map(|m: IMFTransform| m.GetAttributes().and_then(|a| a.SetUINT32(&MF_XVP_DISABLE_FRC, 1)));
                }
            }
            let stride = r.GetCurrentMediaType(V).and_then(|t| t.GetUINT32(&MF_MT_DEFAULT_STRIDE)).map_or(w as i32 * 4, |s| s as i32);
            let dur = r.GetPresentationAttribute(MF_SOURCE_READER_MEDIASOURCE.0 as u32, &MF_PD_DURATION).map_or(0., |p| p.Anonymous.Anonymous.Anonymous.uhVal as f64 / 1e7);
            let fps = two(&MF_MT_FRAME_RATE).map_or(30., |f| f.0 as f64 / f.1 as f64);
            Ok(Reader { r, dur, w, h, fps, stride, gpu: card.is_some(), dev: card.map(|c| c.0), back: Default::default() })
        }
    }

    fn seek(&self, t: f64) -> Result<(), String> {
        let pv = PROPVARIANT {
            Anonymous: PROPVARIANT_0 {
                Anonymous: std::mem::ManuallyDrop::new(PROPVARIANT_0_0 { vt: VT_I8, wReserved1: 0, wReserved2: 0, wReserved3: 0, Anonymous: PROPVARIANT_0_0_0 { hVal: (t * 1e7) as i64 } }),
            },
        };
        unsafe { self.r.SetCurrentPosition(&GUID::zeroed(), &pv).map_err(e) }
    }

    // the next frame's time, how long it stays, and it, still where it was decoded: None at the end
    pub(crate) fn next(&mut self) -> Result<Option<(f64, f64, IMFSample)>, String> {
        loop {
            let (mut flags, mut ts, mut s) = (0u32, 0i64, None::<IMFSample>);
            unsafe { self.r.ReadSample(V, 0, None, Some(&mut flags), Some(&mut ts), Some(&mut s)).map_err(e)? };
            if flags & MF_SOURCE_READERF_ERROR.0 as u32 != 0 {
                return Err("its stream failed".into());
            }
            if let Some(s) = s {
                let dur = unsafe { s.GetSampleDuration() }.ok().filter(|d| *d > 0).map_or(1. / self.fps, |d| d as f64 / 1e7);
                return Ok(Some((ts as f64 / 1e7, dur, s)));
            }
            if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 {
                return Ok(None);
            }
        }
    }

    pub(crate) fn copy(&self, s: &IMFSample) -> Result<Frame, String> {
        // (but for a line all round: an odd size's last one comes out of Windows black)
        let (w, h) = (self.w as usize - 2, self.h as usize - 2);
        let row = (w + 2) * 4;
        let mut px = vec![0u8; row * (h + 2)];
        unsafe {
            let buf = s.ConvertToContiguousBuffer().map_err(e)?;
            let (mut p, mut pitch) = (std::ptr::null_mut::<u8>(), 0i32);
            let own = self.read_back(&buf);
            let two = if own.is_some() { None } else { buf.cast::<IMF2DBuffer>().ok() };
            match &two {
                Some(b) => b.Lock2D(&mut p, &mut pitch).map_err(e)?,
                None if own.is_some() => {
                    if let Some((_, _, m)) = &own {
                        (p, pitch) = (m.pData as *mut u8, m.RowPitch as i32);
                    }
                }
                None => {
                    let mut len = 0;
                    buf.Lock(&mut p, None, Some(&mut len)).map_err(e)?;
                    pitch = self.stride;
                    if (len as usize) < pitch.unsigned_abs() as usize * (h + 2) || (pitch.unsigned_abs() as usize) < (w + 2) * 4 {
                        let _ = buf.Unlock();
                        return Err("a frame cut short".into());
                    }
                    if pitch < 0 {
                        p = p.offset(-(pitch as isize) * (h as isize + 1)); // (its rows from the foot up)
                    }
                }
            }
            for y in 0..h {
                let to = &mut px[(y + 1) * row + 4..][..w * 4];
                to.copy_from_slice(std::slice::from_raw_parts(p.offset((y as isize + 1) * pitch as isize + 4), w * 4));
                for q in to.chunks_exact_mut(4) {
                    q[3] = 255;
                }
            }
            match (&own, &two) {
                (Some((c, t, _)), _) => c.Unmap(t, 0),
                (_, Some(b)) => drop(b.Unlock2D()),
                _ => drop(buf.Unlock()),
            }
        }
        // (its soft copy: each of its pixels the mean of a hundred or so, evenly apart; its mean, theirs)
        let k = 24. / w.max(h) as f64;
        let (sw, sh) = (((w as f64 * k).round() as usize).clamp(1, w), ((h as f64 * k).round() as usize).clamp(1, h));
        let (mut sum, step) = (vec![[0u32; 4]; sw * sh], (w.max(h) / 240).max(1));
        for y in (0..h).step_by(step) {
            for x in (0..w).step_by(step) {
                let (q, s) = (&px[(y + 1) * row + (x + 1) * 4..][..3], &mut sum[y * sh / h * sw + x * sw / w]);
                for i in 0..3 {
                    s[i] += q[i] as u32;
                }
                s[3] += 1;
            }
        }
        let soft: Vec<u8> = sum.iter().flat_map(|s| [s[0], s[1], s[2], 255 * s[3]].map(|v| (v / s[3].max(1)) as u8)).collect();
        let mean = [2, 1, 0].map(|i| soft.iter().skip(i).step_by(4).map(|v| *v as f32).sum::<f32>() / (255 * sw * sh) as f32);
        Ok(Frame { px, size: (w as u32, h as u32), soft, soft_size: (sw as u32, sh as u32), mean })
    }

    // a frame still on the card, copied to the one texture kept for it and mapped: None for a processor's frame (or should
    // any step fail), read by its own lock then
    unsafe fn read_back(&self, buf: &IMFMediaBuffer) -> Option<(ID3D11DeviceContext, ID3D11Texture2D, D3D11_MAPPED_SUBRESOURCE)> {
        let dx: IMFDXGIBuffer = buf.cast().ok()?;
        let mut t: Option<ID3D11Texture2D> = None;
        dx.GetResource(&ID3D11Texture2D::IID, &mut t as *mut _ as *mut _).ok()?;
        let t = t?;
        let d = t.GetDevice().ok()?;
        let c = d.GetImmediateContext().ok()?;
        let mut want = D3D11_TEXTURE2D_DESC::default();
        t.GetDesc(&mut want);
        (want.ArraySize, want.MipLevels, want.Usage, want.BindFlags, want.CPUAccessFlags, want.MiscFlags) = (1, 1, D3D11_USAGE_STAGING, 0, D3D11_CPU_ACCESS_READ.0 as u32, 0);
        let mut back = self.back.borrow_mut();
        let fits = back.as_ref().is_some_and(|b| {
            let mut has = D3D11_TEXTURE2D_DESC::default();
            b.GetDesc(&mut has);
            has == want
        });
        if !fits {
            *back = None;
            d.CreateTexture2D(&want, None, Some(&mut *back)).ok()?;
        }
        let to = back.clone()?;
        c.CopySubresourceRegion(&to, 0, 0, 0, 0, &t, dx.GetSubresourceIndex().ok()?, None);
        let mut m = D3D11_MAPPED_SUBRESOURCE::default();
        c.Map(&to, 0, D3D11_MAP_READ, 0, Some(&mut m)).ok()?;
        Some((c, to, m))
    }
}

/// What a card's driver sets aside as a video starts — 35 to 40 MB, next to none of it used again — handed back once it's
/// under way; what's needed after all it makes again, the next frames the same. Some 10 ms, the decoding thread's alone.
pub(crate) fn settle(d: &ID3D11Device) {
    unsafe {
        let Ok(m) = d.cast::<ID3D11Multithread>() else { return };
        m.Enter(); // (the decoder's own threads share the device: held off meanwhile)
        let _ = d.cast::<IDXGIDevice3>().map(|x| x.Trim());
        m.Leave();
    }
}

// the graphics card, for its decoder and for Windows' video processor
unsafe fn card() -> Result<(ID3D11Device, IMFDXGIDeviceManager), String> {
    let mut d: Option<ID3D11Device> = None;
    D3D11CreateDevice(None, D3D_DRIVER_TYPE_HARDWARE, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_VIDEO_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut d), None, None).map_err(e)?;
    let d = d.ok_or("no card")?;
    let _ = d.cast::<ID3D11Multithread>().map_err(e)?.SetMultithreadProtected(true);
    let (mut n, mut m) = (0, None);
    MFCreateDXGIDeviceManager(&mut n, &mut m).map_err(e)?;
    let m = m.ok_or("no card")?;
    m.ResetDevice(&d, n).map_err(e)?;
    Ok((d, m))
}

#[cfg(test)]
mod tests {
    use super::*;

    // a frame held as it was decoded and copied after the next ones were read is the one copied at once, byte for byte
    // (more clips: NETHERFLOW_ISLAND_CLIPS, ';' between)
    #[test]
    fn a_frame_copied_late_is_the_same() {
        let _on = On::start().unwrap();
        let more = std::env::var("NETHERFLOW_ISLAND_CLIPS").unwrap_or_default();
        for path in more.split(';').filter(|p| !p.is_empty()) {
            for (most, gpu) in [(1024, true), (333, true), (1024, false), (333, false)] {
                let Ok(mut r) = Reader::open(path, most, gpu) else {
                    println!("{path}: not opened ({most}, {gpu})");
                    continue;
                };
                let mut plain = Reader::open(path, most, gpu).unwrap(); // (one that's never settled)
                let mut held = VecDeque::new();
                let mut n = 0;
                while let Ok(Some((_, _, s))) = r.next() {
                    if let Some(d) = r.dev.as_ref().filter(|_| n == 45) {
                        settle(d);
                    }
                    let now = r.copy(&s).unwrap();
                    let same = plain.next().unwrap().unwrap().2;
                    assert!(plain.copy(&same).unwrap().px == now.px, "{path} {most} {gpu}: frame {n}, settled or not");
                    held.push_back((s, now));
                    if held.len() > 2 {
                        let (s, was) = held.pop_front().unwrap();
                        let late = r.copy(&s).unwrap();
                        assert!(late.px == was.px && late.soft == was.soft && late.mean == was.mean, "{path} {most} {gpu}: frame {n}");
                        n += 1;
                    }
                    if n == 300 {
                        break;
                    }
                }
                println!("{path}: {n} frames the same, {}x{}, card {}", r.w, r.h, r.gpu);
                assert!(n > 0);
            }
        }
    }
}
