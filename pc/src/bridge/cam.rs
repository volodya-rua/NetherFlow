// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// The PC's camera for the QR scanner (the page's getUserMedia in openScan): the default camera — the next one, "Switch
// camera", where there are several — read by Windows' own Media Foundation on a thread of its own, each frame put where
// the scanner draws it from, and one in five (about 200 ms apart, as the page's) looked at for a code. On only while the
// scanner's open: dropped, it's let go at once (its source shut, which ends a wait for a frame too). Tests never open the real camera (its light would come on):
// NETHERFLOW_FAKE_CAMERA stands in for it — a picture, or a folder of them shown in turn; "none" or "denied", as
// Windows would say — and with none, a test run has no camera.

use eframe::egui;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex};

/// What it says back.
pub enum Said {
    /// Showing, and how many cameras there are.
    Live(usize),
    /// A code it saw, and what it says.
    Seen(String),
    Gone(Why),
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Why {
    NoCamera,
    /// Windows' camera privacy setting keeps it from the app.
    Denied,
    /// It couldn't be started (another app has it, say) or stopped working.
    Failed,
}

/// Lets the camera go from any thread.
type Off = Arc<Mutex<Option<Box<dyn FnOnce() + Send>>>>;

pub struct Cam {
    stop: Arc<AtomicBool>,
    off: Off,
    /// Its newest frame, not yet drawn.
    pub frame: Arc<Mutex<Option<egui::ColorImage>>>,
}

impl Drop for Cam {
    fn drop(&mut self) {
        self.stop.store(true, Relaxed);
        if let Some(off) = self.off.lock().unwrap().take() {
            off();
        }
    }
}

/// The camera started (the `which`-th, round): what it says, by `say`; `test`: a test run, no real camera.
pub fn start(which: usize, test: bool, ctx: egui::Context, say: impl Fn(Said) + Send + 'static) -> Cam {
    let cam = Cam { stop: Arc::default(), off: Arc::default(), frame: Arc::default() };
    let (stop, off, slot) = (cam.stop.clone(), cam.off.clone(), cam.frame.clone());
    let _ = std::thread::Builder::new().name("camera".into()).spawn(move || {
        let mut n = 0u32;
        // (each frame: false once it's to stop)
        let mut frame = |rgba: Vec<u8>, w: usize, h: usize| {
            if stop.load(Relaxed) {
                return false;
            }
            if n % 5 == 0 {
                if let Some(t) = code_in(&rgba, w, h).filter(|t| !t.is_empty()) {
                    say(Said::Seen(t));
                }
            }
            n += 1;
            *slot.lock().unwrap() = Some(egui::ColorImage::from_rgba_unmultiplied([w, h], &rgba));
            ctx.request_repaint();
            true
        };
        match std::env::var_os("NETHERFLOW_FAKE_CAMERA") {
            Some(f) => fake(f.into(), &say, &mut frame),
            None if test => say(Said::Gone(Why::NoCamera)),
            None => real(which, &stop, &off, &say, &mut frame),
        }
    });
    cam
}

/// What the code in a frame says ("": none) — the frame made 640 px across at most, as the page's camera reading;
/// a picture's (scan.rs) up to 1600. Its clear parts white.
pub(super) fn code_in(rgba: &[u8], w: usize, h: usize) -> Option<String> {
    code_in_at(image::RgbaImage::from_raw(w as u32, h as u32, rgba.to_vec())?, 640)
}

pub(super) fn code_in_at(im: image::RgbaImage, max: u32) -> Option<String> {
    let im = if im.width().max(im.height()) > max { image::DynamicImage::ImageRgba8(im).resize(max, max, image::imageops::FilterType::Triangle).into_rgba8() } else { im };
    let grey: Vec<u8> = im.pixels().map(|p| ((0.2126 * p[0] as f32 + 0.7152 * p[1] as f32 + 0.0722 * p[2] as f32) * p[3] as f32 / 255. + 255. - p[3] as f32).round() as u8).collect();
    Some(crate::people::qr::read(&grey, im.width() as usize, im.height() as usize).unwrap_or_default())
}

/// Windows' frames (blue, green, red and a spare byte each pixel, row by row) as RGBA.
fn rgba(rows: impl Iterator<Item = impl AsRef<[u8]>>, w: usize) -> Vec<u8> {
    let mut out = Vec::new();
    for row in rows {
        out.extend(row.as_ref()[..w * 4].chunks_exact(4).flat_map(|p| [p[2], p[1], p[0], 255]));
    }
    out
}

// the stand-in: its pictures in turn, 15 a second, round and round
fn fake(f: std::path::PathBuf, say: &dyn Fn(Said), frame: &mut dyn FnMut(Vec<u8>, usize, usize) -> bool) {
    match f.to_str() {
        Some("none") => return say(Said::Gone(Why::NoCamera)),
        Some("denied") => return say(Said::Gone(Why::Denied)),
        _ => {}
    }
    let mut files: Vec<_> = if f.is_dir() { std::fs::read_dir(&f).into_iter().flatten().flatten().map(|e| e.path()).collect() } else { vec![f] };
    files.sort();
    let pics: Vec<_> = files.iter().filter_map(|p| image::open(p).ok()).map(|i| i.into_rgba8()).collect();
    if pics.is_empty() {
        return say(Said::Gone(Why::Failed));
    }
    say(Said::Live(1));
    for p in pics.iter().cycle() {
        if !frame(p.as_raw().clone(), p.width() as usize, p.height() as usize) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(66));
    }
}

/// Which of a camera's own modes (width, height, frames a second) to show: the largest up to 1280 by 720 (the page's
/// ideal) at 25 a second or more — not its biggest, often a few a second; none such, the camera's own choice.
fn pick(modes: &[(u32, u32, f32)]) -> Option<usize> {
    modes.iter().enumerate().filter(|(_, m)| m.0 <= 1280 && m.1 <= 720 && m.2 >= 25.).max_by_key(|(_, m)| m.0 * m.1).map(|(i, _)| i)
}

#[cfg(not(windows))]
fn real(_: usize, _: &AtomicBool, _: &Off, say: &dyn Fn(Said), _: &mut dyn FnMut(Vec<u8>, usize, usize) -> bool) {
    say(Said::Gone(Why::NoCamera))
}

#[cfg(windows)]
fn real(which: usize, stop: &AtomicBool, off: &Off, say: &dyn Fn(Said), frame: &mut dyn FnMut(Vec<u8>, usize, usize) -> bool) {
    use windows::Win32::Foundation::E_ACCESSDENIED;
    use windows::Win32::Media::MediaFoundation::*;
    use windows::core::Interface;
    let Ok(_on) = crate::island::video::On::start() else { return say(Said::Gone(Why::Failed)) };
    let why = |e: windows::core::Error| if e.code() == E_ACCESSDENIED { Why::Denied } else { Why::Failed };
    unsafe {
        // the cameras
        let devs = (|| {
            let mut a = None;
            MFCreateAttributes(&mut a, 1)?;
            let a = a.ok_or(windows::core::Error::empty())?;
            a.SetGUID(&MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE, &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_GUID)?;
            let (mut list, mut n) = (std::ptr::null_mut(), 0u32);
            MFEnumDeviceSources(&a, &mut list, &mut n)?;
            if list.is_null() {
                return Ok(Vec::new());
            }
            let devs: Vec<IMFActivate> = std::slice::from_raw_parts_mut(list, n as usize).iter_mut().filter_map(Option::take).collect();
            windows::Win32::System::Com::CoTaskMemFree(Some(list as _));
            Ok::<_, windows::core::Error>(devs)
        })();
        let devs = match devs {
            Ok(d) if !d.is_empty() => d,
            Ok(_) => return say(Said::Gone(Why::NoCamera)),
            Err(e) => return say(Said::Gone(why(e))),
        };
        let dev = &devs[which % devs.len()];
        let src: IMFMediaSource = match dev.ActivateObject() {
            Ok(s) => s,
            Err(e) => return say(Said::Gone(why(e))),
        };
        // (Media Foundation's objects work from any thread)
        struct Src(IMFMediaSource);
        unsafe impl Send for Src {}
        impl Src {
            fn off(self) {
                let _ = unsafe { self.0.Shutdown() };
            }
        }
        let s2 = Src(src.clone());
        *off.lock().unwrap() = Some(Box::new(move || s2.off()));
        if stop.load(Relaxed) {
            let _ = src.Shutdown();
            let _ = dev.ShutdownObject();
            return;
        }
        // its frames, turned to RGB32 by Windows, until it's to stop
        let r = (|| {
            let mut a = None;
            MFCreateAttributes(&mut a, 1)?;
            let a = a.ok_or(windows::core::Error::empty())?;
            a.SetUINT32(&MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, 1)?;
            let rd = MFCreateSourceReaderFromMediaSource(&src, &a)?;
            let s = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
            let mt = MFCreateMediaType()?;
            mt.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
            mt.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_RGB32)?;
            // its own mode first (the page asks for 1280 by 720), at that size
            let natives: Vec<IMFMediaType> = (0..).map_while(|i| rd.GetNativeMediaType(s, i).ok()).collect();
            let modes: Vec<_> = natives
                .iter()
                .map(|t| {
                    let (sz, fr) = (t.GetUINT64(&MF_MT_FRAME_SIZE).unwrap_or(0), t.GetUINT64(&MF_MT_FRAME_RATE).unwrap_or(0));
                    ((sz >> 32) as u32, sz as u32, (fr >> 32) as f32 / (fr as u32).max(1) as f32)
                })
                .collect();
            if let Some(i) = pick(&modes) {
                if rd.SetCurrentMediaType(s, None, &natives[i]).is_ok() {
                    mt.SetUINT64(&MF_MT_FRAME_SIZE, (modes[i].0 as u64) << 32 | modes[i].1 as u64)?;
                }
            }
            rd.SetCurrentMediaType(s, None, &mt)?;
            let size_of = || -> windows::core::Result<(usize, usize, i32)> {
                let cur = rd.GetCurrentMediaType(s)?;
                let size = cur.GetUINT64(&MF_MT_FRAME_SIZE)?;
                let (w, h) = ((size >> 32) as usize, (size & 0xffff_ffff) as usize);
                Ok((w, h, cur.GetUINT32(&MF_MT_DEFAULT_STRIDE).map_or(w as i32 * 4, |v| v as i32)))
            };
            let (mut w, mut h, mut stride) = size_of()?;
            say(Said::Live(devs.len()));
            loop {
                let (mut flags, mut sample) = (0u32, None);
                rd.ReadSample(s, 0, None, Some(&mut flags), None, Some(&mut sample))?;
                if flags & (MF_SOURCE_READERF_ENDOFSTREAM.0 | MF_SOURCE_READERF_ERROR.0) as u32 != 0 {
                    return Err(windows::core::Error::empty()); // (unplugged)
                }
                if flags & MF_SOURCE_READERF_CURRENTMEDIATYPECHANGED.0 as u32 != 0 {
                    (w, h, stride) = size_of()?;
                }
                let Some(sample) = sample else {
                    if stop.load(Relaxed) {
                        return Ok(());
                    }
                    continue;
                };
                let buf = sample.ConvertToContiguousBuffer()?;
                // (its rows top first: a 2-D buffer says where, else its stride — negative, from the foot up)
                let (mut p, mut pitch, two) = (std::ptr::null_mut::<u8>(), stride, buf.cast::<IMF2DBuffer>().ok());
                match &two {
                    Some(b) => {
                        b.Lock2D(&mut p, &mut pitch)?;
                        if (buf.GetCurrentLength()? as usize) < pitch.unsigned_abs() as usize * h {
                            let _ = b.Unlock2D();
                            continue;
                        }
                    }
                    None => {
                        let mut len = 0;
                        buf.Lock(&mut p, None, Some(&mut len))?;
                        if (len as usize) < pitch.unsigned_abs() as usize * h {
                            let _ = buf.Unlock();
                            continue;
                        }
                        if pitch < 0 {
                            p = p.offset(-(pitch as isize) * (h as isize - 1));
                        }
                    }
                }
                let px = rgba((0..h).map(|y| std::slice::from_raw_parts(p.offset(y as isize * pitch as isize), w * 4)), w);
                let _ = match &two {
                    Some(b) => b.Unlock2D(),
                    None => buf.Unlock(),
                };
                if !frame(px, w, h) {
                    return Ok(());
                }
            }
        })();
        // (let go at once: its light off)
        let _ = src.Shutdown();
        let _ = dev.ShutdownObject();
        // (shut by the scanner closing: nothing to say)
        if let (Err(e), false) = (r, stop.load(Relaxed)) {
            say(Said::Gone(why(e)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Windows' blue-first frames come out RGBA, the spare byte opaque, a row's padding left out
    #[test]
    fn frames_turn_rgba() {
        let rows = [vec![1u8, 2, 3, 0, 10, 20, 30, 99, 7, 7], vec![4, 5, 6, 0, 40, 50, 60, 0, 7, 7]];
        assert_eq!(rgba(rows.iter(), 2), vec![3, 2, 1, 255, 30, 20, 10, 255, 6, 5, 4, 255, 60, 50, 40, 255]);
    }

    // the camera's mode: the largest up to 1280 by 720 at 25 a second or more, never its slow biggest or its 4K
    #[test]
    fn a_smooth_mode_is_picked() {
        let modes = [(2592, 1944, 5.), (1920, 1080, 30.), (640, 480, 30.), (1280, 720, 10.), (1280, 720, 30.), (320, 240, 30.)];
        assert_eq!(pick(&modes), Some(4));
        assert_eq!(pick(&[(1920, 1080, 30.), (1280, 720, 15.)]), None, "none such: the camera's own choice");
    }

    // a camera's frame of the Listen together code (as Windows gives it, blue first) read as the camera reads it
    #[test]
    fn a_frame_s_code_is_read() {
        let im = image::open(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/pic-qr-tg.png")).unwrap().into_rgba8();
        let (w, h) = (im.width() as usize, im.height() as usize);
        let bgrx: Vec<Vec<u8>> = im.rows().map(|r| r.flat_map(|p| [p[2], p[1], p[0], 0]).collect()).collect();
        assert_eq!(code_in(&rgba(bgrx.iter(), w), w, h).as_deref(), Some("https://volodya-rua.github.io/NetherFlow/p/#t.ABCDEFGHJ"));
        assert_eq!(code_in(&vec![255; 64 * 48 * 4], 64, 48).as_deref(), Some(""), "a blank frame: no code");
    }
}
