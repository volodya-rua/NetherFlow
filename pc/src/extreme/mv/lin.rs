// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
//! The music video on Linux (Windows' is mf, Media Foundation): its AV1 stream — YouTube's fragmented MP4, the one codec
//! decoded here in Rust (rav1d, already the Pictures background's: edges/pictures/avif.rs) — read a part at a time, the
//! next one fetched while this one's decoded, as Windows' Parts reads its H.264; each frame turned to the same two
//! planes (NV12) Windows gives, so all after it — the screen's frame picked, the drift, the colours — is the same code.
//! A video with no AV1 stream isn't offered here (codecs): the next found is tried, as with one whose stream can't be had.
use super::{be, boxes, fetch, index, kid, samples, Fetch, Index, Pic, Sample, Sh, Vid, AHEAD, PICS};
use rav1d::include::dav1d::data::Dav1dData;
use rav1d::include::dav1d::dav1d::{Dav1dContext, Dav1dSettings};
use rav1d::include::dav1d::picture::Dav1dPicture;
use rav1d::src::lib as dav1d;
use std::ptr::NonNull;
use std::sync::atomic::Ordering;
use std::sync::Arc;

/// (Windows starts Media Foundation per thread; nothing to start here)
pub struct On;
impl On {
    pub fn start() -> Result<On, String> {
        Ok(On)
    }
}

/// On battery: a mains supply there, and none of them plugged in (as Windows' GetSystemPowerStatus's ac).
pub fn on_battery() -> bool {
    let mut mains = false;
    for e in std::fs::read_dir("/sys/class/power_supply").into_iter().flatten().flatten() {
        if std::fs::read_to_string(e.path().join("type")).is_ok_and(|t| t.trim() == "Mains") {
            if std::fs::read_to_string(e.path().join("online")).is_ok_and(|o| o.trim() == "1") {
                return false;
            }
            mains = true;
        }
    }
    mains
}

/// The streams decoded here: AV1's.
pub fn codecs() -> Vec<&'static str> {
    vec!["av01"]
}

// The video track in a fragmented MP4's first bytes, AV1's only: as track() reads H.264's, its set-up the av1C box's
// sequence header (given before a part's first frame: a part starts with a key frame)
fn track(head: &[u8]) -> Option<Vid> {
    let moov = kid(head, b"moov")?;
    let trex = |id: u32| kid(moov, b"mvex").and_then(|m| boxes(m).filter(|x| x.0 == b"trex").map(|x| x.1).find(|t| be(t, 4, 4) == Some(id as u64)));
    boxes(moov).filter(|x| x.0 == b"trak").find_map(|(_, trak, _)| {
        let mdia = kid(trak, b"mdia")?;
        if kid(mdia, b"hdlr")?.get(8..12)? != b"vide" {
            return None;
        }
        let (tkhd, mdhd) = (kid(trak, b"tkhd")?, kid(mdia, b"mdhd")?);
        let id = be(tkhd, if *tkhd.first()? == 1 { 20 } else { 12 }, 4)? as u32;
        let scale = be(mdhd, if *mdhd.first()? == 1 { 20 } else { 12 }, 4)? as u32;
        let stsd = kid(kid(kid(mdia, b"minf")?, b"stbl")?, b"stsd")?;
        let (kind, entry, _) = boxes(stsd.get(8..)?).next()?;
        if kind != b"av01" {
            return None;
        }
        let setup = kid(entry.get(78..)?, b"av1C").and_then(|c| c.get(4..)).unwrap_or_default().to_vec();
        let shift = kid(trak, b"edts").and_then(|e| kid(e, b"elst")).and_then(|l| {
            let (v1, n) = (*l.first()? == 1, be(l, 4, 4)? as usize);
            (0..n.min(64)).find_map(|i| {
                let t = if v1 { be(l, 16 + 20 * i, 8)? as i64 } else { be(l, 12 + 12 * i, 4)? as u32 as i32 as i64 };
                (t >= 0).then_some(t)
            })
        });
        let d = trex(id).map_or((0, 0), |t| (be(t, 12, 4).unwrap_or(0) as u32, be(t, 16, 4).unwrap_or(0) as u32));
        Some(Vid { id, w: be(entry, 24, 2)? as u32, h: be(entry, 26, 2)? as u32, scale, shift: shift.unwrap_or(0), nal: 0, setup, defaults: d })
    })
}

// (dav1d's "not yet", −EAGAIN)
const EAGAIN: i32 = -11;

// a decoded frame, let go when dropped
struct Frame(Dav1dPicture);
impl Drop for Frame {
    fn drop(&mut self) {
        unsafe { dav1d::dav1d_picture_unref(Some(NonNull::from(&mut self.0))) };
    }
}

// A fragmented MP4 from one of its parts on: each part fetched (the next while this one's decoded), its frames given
// rav1d with their times, the pictures out as NV12
struct Reader {
    c: Option<Dav1dContext>,
    in_: Dav1dData,
    tr: Vid,
    spans: Vec<(u64, u64, f64)>, // (each part's first byte, its last, its time)
    get: Fetch,
    next: usize,
    fetching: Option<(u64, f64, std::thread::JoinHandle<Result<Vec<u8>, String>>)>,
    buf: Vec<u8>,
    queue: std::collections::VecDeque<Sample>,
    fresh: bool,
    idle: u8,
    fps: f64,
}

impl Drop for Reader {
    fn drop(&mut self) {
        unsafe {
            dav1d::dav1d_data_unref(Some(NonNull::from(&mut self.in_)));
            dav1d::dav1d_close(Some(NonNull::from(&mut self.c)));
        }
    }
}

impl Reader {
    fn parts(tr: &Vid, ix: &Index, k: usize, get: Fetch) -> Result<Reader, String> {
        let spans: Vec<(u64, u64, f64)> = ix.parts.iter().enumerate().skip(k).map(|(i, p)| (p.1, ix.parts.get(i + 1).map_or(ix.bytes, |q| q.1).saturating_sub(1), p.0)).collect();
        let mut r = Reader { c: None, in_: Dav1dData::default(), tr: tr.clone(), spans, get, next: 0, fetching: None, buf: Vec::new(), queue: Default::default(), fresh: true, idle: 0, fps: 30. };
        let mut set = std::mem::MaybeUninit::<Dav1dSettings>::uninit();
        unsafe {
            dav1d::dav1d_default_settings(NonNull::new(set.as_mut_ptr()).ok_or("no settings")?);
            let mut set = set.assume_init();
            // (its threads as the computer's cores, a few frames at once: without assembly one at a time is too slow)
            let cores = std::thread::available_parallelism().map_or(4, |n| n.get()) as i32;
            (set.n_threads, set.max_frame_delay, set.all_layers) = (cores.min(8), (cores / 2).clamp(1, 4), 0);
            if dav1d::dav1d_open(Some(NonNull::from(&mut r.c)), Some(NonNull::from(&mut set))).0 != 0 || r.c.is_none() {
                return Err("the AV1 decoder didn't start".into());
            }
        }
        r.fetch_next();
        if !r.take()? {
            return Err("no part there".into());
        }
        Ok(r)
    }

    fn fetch_next(&mut self) {
        if let Some(&(a, z, t)) = self.spans.get(self.next) {
            let get = self.get.clone();
            self.fetching = Some((a, t, std::thread::spawn(move || get(a, z))));
            self.next += 1;
        }
    }

    // the part fetched to be decoded next, and the one after it fetched meanwhile: false, none left
    fn take(&mut self) -> Result<bool, String> {
        let Some((a, t, h)) = self.fetching.take() else { return Ok(false) };
        self.buf = h.join().map_err(|_| "its fetch fell over".to_string())??;
        self.queue = samples(&self.buf, &self.tr, a, t).into();
        if self.queue.is_empty() {
            return Err(format!("no frames in its part at {t:.1} s"));
        }
        let mut d: Vec<i64> = self.queue.iter().map(|s| s.dur).filter(|&d| d > 0).collect();
        d.sort_unstable();
        if let Some(&m) = d.get(d.len() / 2) {
            self.fps = self.tr.scale as f64 / m as f64;
        }
        self.fresh = true;
        self.fetch_next();
        Ok(true)
    }

    // the next frame, in the order shown; None at its end
    fn next(&mut self) -> Result<Option<Pic>, String> {
        let c = self.c.ok_or("no decoder")?;
        loop {
            unsafe {
                if self.in_.sz == 0 {
                    if let Some(s) = self.queue.pop_front() {
                        let setup = if std::mem::take(&mut self.fresh) { &self.tr.setup[..] } else { &[] };
                        let len = setup.len() + s.at.len();
                        let p = dav1d::dav1d_data_create(Some(NonNull::from(&mut self.in_)), len);
                        if p.is_null() {
                            return Err("no memory".into());
                        }
                        std::ptr::copy_nonoverlapping(setup.as_ptr(), p, setup.len());
                        std::ptr::copy_nonoverlapping(self.buf[s.at.clone()].as_ptr(), p.add(setup.len()), s.at.len());
                        self.in_.m.timestamp = s.pts;
                        self.idle = 0;
                    } else if self.take()? {
                        continue;
                    }
                }
                if self.in_.sz != 0 {
                    let r = dav1d::dav1d_send_data(Some(c), Some(NonNull::from(&mut self.in_))).0;
                    if r != 0 && r != EAGAIN {
                        return Err(format!("a frame AV1 couldn't read ({r})"));
                    }
                } else {
                    self.idle += 1; // (none left to give: what it's decoding comes out, then nothing)
                }
                let mut f = Frame(Dav1dPicture::default());
                match dav1d::dav1d_get_picture(Some(c), Some(NonNull::from(&mut f.0))).0 {
                    0 => return Ok(self.nv12(&f)),
                    EAGAIN if self.idle < 3 => {}
                    EAGAIN => return Ok(None),
                    r => return Err(format!("AV1 decoding failed ({r})")),
                }
            }
        }
    }

    // a picture as NV12 (8 bits: a deeper one's top 8), its time in the video
    fn nv12(&self, f: &Frame) -> Option<Pic> {
        let p = &f.0;
        let (w, h, bits) = (p.p.w as usize & !1, p.p.h as usize & !1, p.p.bpc as u32);
        if w == 0 || h == 0 || p.p.layout as u32 != 1 {
            return None; // (4:2:0 only, as YouTube's are)
        }
        let seq = unsafe { p.seq_hdr?.as_ref() };
        let m601 = match seq.mtrx as u32 {
            5 | 6 => true,
            2 => h < 720, // (unsaid: as Windows takes it)
            _ => false,
        };
        let (sy, sc) = (p.stride[0] as usize, p.stride[1] as usize);
        let (pl, pu, pv) = (p.data[0]?.as_ptr() as *const u8, p.data[1]?.as_ptr() as *const u8, p.data[2]?.as_ptr() as *const u8);
        let mut y = Vec::with_capacity(w * h);
        let mut uv = Vec::with_capacity(w * h / 2);
        unsafe {
            if bits == 8 {
                for r in 0..h {
                    y.extend_from_slice(std::slice::from_raw_parts(pl.add(r * sy), w));
                }
                for r in 0..h / 2 {
                    let (u, v) = (std::slice::from_raw_parts(pu.add(r * sc), w / 2), std::slice::from_raw_parts(pv.add(r * sc), w / 2));
                    uv.extend(u.iter().zip(v).flat_map(|(&a, &b)| [a, b]));
                }
            } else {
                let sh = bits - 8;
                let row = |base: *const u8, st: usize, r: usize, n: usize| std::slice::from_raw_parts(base.add(r * st) as *const u16, n);
                for r in 0..h {
                    y.extend(row(pl, sy, r, w).iter().map(|&x| (x >> sh).min(255) as u8));
                }
                for r in 0..h / 2 {
                    let (u, v) = (row(pu, sc, r, w / 2), row(pv, sc, r, w / 2));
                    uv.extend(u.iter().zip(v).flat_map(|(&a, &b)| [(a >> sh).min(255) as u8, (b >> sh).min(255) as u8]));
                }
            }
        }
        let t = p.m.timestamp as f64 / self.tr.scale.max(1) as f64;
        Some(Pic { n: PICS.fetch_add(1, Ordering::Relaxed), t, w: w as u32, h: h as u32, y, uv, m601 })
    }
}

/// The decoder's thread, as Windows' (mf::decode): the video's index and track from its first 64 KB, opened at each jump
/// from the part it falls in, frames decoded a few ahead of where it should be.
pub fn decode(url: &str, real: Option<&str>, sh: &Sh) {
    let (lock, cv) = &**sh;
    let r = (|| -> Result<(), String> {
        let get = fetch(real.unwrap_or(url), real.is_some());
        let head = match real {
            Some(u) => crate::stream::video_part(u, 0, 65535).ok().filter(|r| matches!(r.0, 200 | 206)).map(|r| r.2),
            None => get(0, 65535).ok(),
        };
        let tr = head.as_deref().and_then(track).ok_or("not an AV1 video in parts")?;
        let ix = head.as_deref().and_then(index).ok_or("no index in it")?;
        let open = |t: f64| -> Result<Reader, String> {
            let t0 = std::time::Instant::now();
            let k = ix.at(t);
            let r = Reader::parts(&tr, &ix, k, get.clone())?;
            let mut s = lock.lock().unwrap();
            (s.dur, s.fps) = (ix.end, r.fps);
            s.log.push(format!("mv opened in {:.2} s | {:.0} s long | from its part at {:.1} s | read here (AV1)", t0.elapsed().as_secs_f64(), ix.end, ix.parts[k].0));
            Ok(r)
        };
        let dur = ix.end;
        let mut v: Option<Reader> = None;
        let (mut from, mut late, mut fresh) = (f64::NEG_INFINITY, None::<Arc<Pic>>, false);
        let (mut sought, mut lands) = (None::<(f64, std::time::Instant)>, None::<std::time::Instant>);
        let mut any = false;
        loop {
            let seek = {
                let mut s = lock.lock().unwrap();
                loop {
                    if s.stop {
                        return Ok(());
                    }
                    let want = s.now();
                    if s.seek.is_some() || (!s.ended && s.ready.iter().filter(|p| p.t > want).count() < AHEAD) {
                        break s.seek.take();
                    }
                    let wait = if s.at.is_some() { 0.5 / s.fps.max(1.) } else { 0.25 };
                    s = cv.wait_timeout(s, std::time::Duration::from_secs_f64(wait)).unwrap().0;
                }
            };
            if let Some(t) = seek {
                let t = if dur > 3. { t.min(dur - 3.) } else { t }.max(0.);
                v = Some(open(t)?);
                let fps = v.as_ref().map_or(30., |r| r.fps);
                (from, late, fresh) = (t - 1. / fps, None, true);
                (sought, lands) = (Some((t, std::time::Instant::now())), Some(std::time::Instant::now()));
                continue;
            }
            let r = match v.as_mut() {
                Some(r) => r,
                None => v.insert(open(0.)?),
            };
            let fps = r.fps;
            let got = r.next()?;
            if got.is_none() && !any {
                return Err("no frames in it".into());
            }
            any |= got.is_some();
            let mut s = lock.lock().unwrap();
            if let (Some(p), Some((t, at)), None) = (&got, sought, s.seek) {
                s.log.push(format!("mv decoded {:.2} for a jump to {t:.2} in {:.2} s", p.t, at.elapsed().as_secs_f64()));
                sought = None;
            }
            match got {
                None => {
                    if s.ready.is_empty() && s.seek.is_none() {
                        s.ready.extend(late.take());
                    }
                    s.ended = true;
                }
                Some(_) if s.seek.is_some() => {}
                Some(p) if fresh && s.free => {
                    (fresh, lands) = (false, None);
                    if p.t < s.now() - 1. / fps {
                        (s.landed, s.want) = (Some(p.t), p.t);
                    }
                    s.ready.push_back(Arc::new(p));
                }
                Some(p) if p.t < from || p.t < s.now() - 1. / fps => late = Some(Arc::new(p)),
                Some(p) => {
                    if let Some(at) = lands.take() {
                        s.log.push(format!("mv caught up at {:.2} in {:.2} s", p.t, at.elapsed().as_secs_f64()));
                    }
                    if p.t <= s.want {
                        let want = s.want;
                        s.ready.retain(|q| q.t > want);
                    }
                    s.ready.push_back(Arc::new(p));
                }
            }
            drop(s);
            cv.notify_all();
        }
    })();
    if let Err(x) = r {
        lock.lock().unwrap().err = Some(x);
        cv.notify_all();
    }
}
