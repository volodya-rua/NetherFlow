// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// Your picture or video, moving through a story's video (the user's word, 19 Dec: "make the gif and video backgrounds
// move in the story"): a moving picture's frames (a GIF, an animated WebP, PNG or AVIF, read as the Pictures background
// reads them) or a video's (read by Windows' Media Foundation as the island's is, its sound never), each at its own
// time from the clip's start — read as the story's made, one at a time, and from the file's start again when it's
// shorter than the clip. Never held whole: a long or a 4K one costs a frame's memory.
use image::RgbaImage;

/// A frame, made into a picture only when it's the one shown (a video's frames passed over cost nothing).
pub type Shot = Box<dyn FnOnce() -> Option<RgbaImage>>;
type Frames<T> = Box<dyn Iterator<Item = (T, f64)>>;

/// A moving background played through the clip: its frames as they come, each with how long it's shown (s), read
/// again from its start (`open`) when they run out.
pub struct Play<T> {
    open: Box<dyn FnMut() -> Option<Frames<T>>>,
    it: Option<Frames<T>>,
    end: f64, // (when the frame showing goes, seconds into the clip)
    shown: bool,
}

impl<T> Play<T> {
    pub fn new(open: Box<dyn FnMut() -> Option<Frames<T>>>) -> Play<T> {
        Play { open, it: None, end: 0., shown: false }
    }

    /// The frame showing `t` seconds into the clip, if it isn't the one given last time (`t` only goes on). Those it
    /// passed over are let go unmade.
    pub fn at(&mut self, t: f64) -> Option<T> {
        let (mut new, mut dry) = (None, 0);
        while !self.shown || t >= self.end {
            match self.it.as_mut().and_then(|i| i.next()) {
                Some((x, d)) => (new, self.end, self.shown, dry) = (Some(x), self.end + d.max(0.001), true, 0),
                // (run out: from its start again — one that gives nothing even then is left as it is)
                None if dry < 2 => (self.it, dry) = ((self.open)(), dry + 1),
                None => break,
            }
        }
        new
    }
}

pub fn is_video(path: &str) -> bool {
    let ext = std::path::Path::new(path).extension().map_or(String::new(), |e| e.to_string_lossy().to_lowercase());
    crate::edges::VIDEOS.split(';').any(|k| k.trim_start_matches("*.") == ext)
}

/// Your picture or video, if it moves, played from its start for a story of w × h: Ok(None) a still picture; Err why
/// it can't be shown.
pub fn open(path: &str, w: usize, h: usize) -> Result<Option<Play<Shot>>, String> {
    if is_video(path) {
        return video(path, w, h).map(Some);
    }
    let bytes: std::sync::Arc<[u8]> = std::fs::read(path).map_err(|_| "couldn't be opened")?.into();
    if crate::edges::moving_frames(&bytes).is_none() {
        return Ok(None);
    }
    Ok(Some(Play::new(Box::new(move || Some(Box::new(crate::edges::moving_frames(&bytes)?.map(|(im, d)| (Box::new(move || Some(im)) as Shot, d))) as Frames<Shot>)))))
}

pub fn video(path: &str, w: usize, h: usize) -> Result<Play<Shot>, String> {
    Ok(video_at(path, video_most(path, w, h)?))
}

/// The long side a video's read at for a story of w × h: the size it's shown filling the story — never larger than it
/// is (a 4K one is shrunk by Windows as it's read). Opens it once, to see its size.
#[cfg(windows)]
pub fn video_most(path: &str, w: usize, h: usize) -> Result<u32, String> {
    use crate::island::video::{On, Reader};
    let _on = On::start()?;
    let full = Reader::open(path, u32::MAX, true).or_else(|_| Reader::open(path, u32::MAX, false)).map_err(|_| "couldn't be played")?;
    let k = (w as f64 / full.w as f64).max(h as f64 / full.h as f64);
    Ok((full.w.max(full.h) as f64 * k).ceil() as u32)
}

/// A video played from its start, read at `most` (see video_most) — opened only when its first frame is asked for.
#[cfg(windows)]
pub fn video_at(path: &str, most: u32) -> Play<Shot> {
    use crate::island::video::{On, Reader};
    // (its frames: each one's picture made when it's shown, its pixels blue first with a line all round, as the
    // island's are)
    struct Vid {
        r: Reader,
        _on: On, // (Media Foundation stopped after the file's let go)
    }
    impl Iterator for Vid {
        type Item = (Shot, f64);
        fn next(&mut self) -> Option<(Shot, f64)> {
            let (_, d, s) = self.r.next().ok()??;
            let r = self.r.clone();
            let shot = move || {
                let f = r.copy(&s).ok()?;
                let (w, h) = f.size;
                Some(RgbaImage::from_fn(w, h, |x, y| {
                    let i = ((y + 1) * (w + 2) + x + 1) as usize * 4;
                    image::Rgba([f.px[i + 2], f.px[i + 1], f.px[i], 255])
                }))
            };
            Some((Box::new(shot) as Shot, d))
        }
    }
    let path = path.to_string();
    Play::new(Box::new(move || {
        let on = On::start().ok()?;
        let r = Reader::open(&path, most, true).or_else(|_| Reader::open(&path, most, false)).ok()?;
        Some(Box::new(Vid { r, _on: on }) as Frames<Shot>)
    }))
}
#[cfg(not(windows))]
pub fn video_most(_: &str, _: usize, _: usize) -> Result<u32, String> {
    Err("videos are read on Windows".into())
}
#[cfg(not(windows))]
pub fn video_at(_: &str, _: u32) -> Play<Shot> {
    Play::new(Box::new(|| None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::rc::Rc;

    // (a file of frames shown for `secs` each, played; which frame shows at each time asked — the last when it's the same —
    // and how many times it was read from its start)
    fn played(secs: &'static [f64], at: &[f64]) -> (Vec<usize>, usize) {
        let opened = Rc::new(Cell::new(0));
        let o = opened.clone();
        let mut p = Play::new(Box::new(move || {
            o.set(o.get() + 1);
            Some(Box::new(secs.iter().copied().enumerate()) as Frames<usize>)
        }));
        let mut last = usize::MAX;
        let shown = at.iter().map(|t| {
            last = p.at(*t).unwrap_or(last);
            last
        });
        (shown.collect(), opened.get())
    }

    // each frame at its own time: a frame shown longer stays longer; passed over when the story's frames are further apart
    #[test]
    fn each_frame_at_its_own_time() {
        let (shown, opened) = played(&[0.5, 0.25, 0.25, 1.0], &[0., 0.2, 0.5, 0.7, 0.8, 1.5, 1.9]);
        assert_eq!(shown, [0, 0, 1, 1, 2, 3, 3]);
        assert_eq!(opened, 1);
        // (a 30-a-second story of a 10-a-second picture: each frame three times)
        let (shown, _) = played(&[0.1; 6], &(0..9).map(|i| i as f64 / 30. + 1e-6).collect::<Vec<_>>());
        assert_eq!(shown, [0, 0, 0, 1, 1, 1, 2, 2, 2]);
        // (a 60-a-second video in a 30-a-second story: every other one)
        let (shown, _) = played(&[1. / 60.; 8], &[0., 1. / 30. + 1e-6, 2. / 30. + 1e-6]);
        assert_eq!(shown, [0, 2, 4]);
    }

    // a file shorter than the clip: round again from its start, as many times as it takes
    #[test]
    fn a_shorter_file_loops() {
        let (shown, opened) = played(&[0.5, 0.5], &[0., 0.6, 1.0, 1.6, 2.0, 3.2]);
        assert_eq!(shown, [0, 1, 0, 1, 0, 0]);
        assert_eq!(opened, 4);
    }

    // a file longer than the clip: never round again
    #[test]
    fn a_longer_file_plays_on() {
        let (shown, opened) = played(&[1.; 20], &[0., 5.5, 9.9, 14.999]);
        assert_eq!(shown, [0, 5, 9, 14]);
        assert_eq!(opened, 1);
    }

    // one with no frames, or that can't be read again: nothing, and never stuck
    #[test]
    fn nothing_to_play() {
        let (shown, _) = played(&[], &[0., 1.]);
        assert_eq!(shown, [usize::MAX; 2]);
        let mut p: Play<usize> = Play::new(Box::new(|| None));
        assert_eq!(p.at(0.), None);
    }

    #[test]
    fn videos_by_their_kind() {
        assert!(is_video("C:/a/b.MP4") && is_video("x.webm") && !is_video("x.gif") && !is_video("x"));
    }
}
