// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
//! A GIF read without Windows (Linux, Android: the image crate isn't built with its GIF reader here, and no crate is
//! added) — as Windows' decoder reads it for wic_reel(): its size, its count of frames and of plays (NETSCAPE's loop
//! count: none, once; 0, for ever), each frame laid over the last where it isn't clear, the last put away as it says
//! (2: its part cleared; 3: put back as it was before it), shown for its delay. Its codes unpacked here (LZW, as GIF
//! packs them).

use super::{shown_for, Reel};
use std::sync::Arc;

/// A GIF's reel (a still one too: `still`), up to `most` across. None: not a GIF, a bigger one, or a still one unasked.
pub(super) fn reel(bytes: &Arc<[u8]>, most: u32, still: bool) -> Option<Reel> {
    let b: &[u8] = bytes;
    if !(b.starts_with(b"GIF87a") || b.starts_with(b"GIF89a")) || b.len() < 13 {
        return None;
    }
    let size = (u16::from_le_bytes([b[6], b[7]]) as u32, u16::from_le_bytes([b[8], b[9]]) as u32);
    if size.0 == 0 || size.1 == 0 || size.0.max(size.1) > most || size.0 as u64 * size.1 as u64 * 4 > super::MOST_READ {
        return None;
    }
    let mut at = 13;
    let gct = (b[10] & 0x80 != 0).then(|| {
        let n = 3 << ((b[10] & 7) + 1);
        let t = (at, n);
        at += n;
        t
    });
    // (a first look through it: its frames counted, its plays read)
    let (mut n, mut plays, mut i) = (0, 1, at);
    while let Some(&k) = b.get(i) {
        match k {
            0x21 => {
                if b.get(i + 1) == Some(&0xff) && b.get(i + 2) == Some(&11) && matches!(b.get(i + 3..i + 14), Some(b"NETSCAPE2.0" | b"ANIMEXTS1.0")) {
                    if let Some([3, 1, lo, hi]) = b.get(i + 14..i + 18) {
                        plays = match u16::from_le_bytes([*lo, *hi]) as u32 {
                            0 => 0,
                            c => c + 1,
                        };
                    }
                }
                i = blocks_end(b, i + 2)?;
            }
            0x2c => {
                let p = *b.get(i + 9)?;
                i += 10 + if p & 0x80 != 0 { 3 << ((p & 7) + 1) } else { 0 };
                i = blocks_end(b, i + 1)?;
                n += 1;
            }
            _ => break, // (0x3b, its end; anything else ends it too)
        }
    }
    if n == 0 || (n < 2 && !still) {
        return None;
    }
    let frames = Frames { b: bytes.clone(), at, gct, size, canvas: image::RgbaImage::new(size.0, size.1), after: None };
    Some(Reel { n, plays, frames: Box::new(frames) })
}

// past a run of sub-blocks from `i` (each its length, then that many bytes; 0 ends them)
fn blocks_end(b: &[u8], mut i: usize) -> Option<usize> {
    loop {
        let n = *b.get(i)? as usize;
        i += 1 + n;
        if n == 0 {
            return Some(i);
        }
    }
}

struct Frames {
    b: Arc<[u8]>,
    at: usize,
    gct: Option<(usize, usize)>, // (its colour table: where, how long)
    size: (u32, u32),
    canvas: image::RgbaImage,
    after: Option<(u8, [u32; 4], Option<image::RgbaImage>)>, // (the last frame's disposal, its part, what was under it)
}

impl Iterator for Frames {
    type Item = (image::RgbaImage, f64);
    fn next(&mut self) -> Option<Self::Item> {
        match self.after.take() {
            Some((2, [x0, y0, w, h], _)) => {
                for y in y0..(y0 + h).min(self.size.1) {
                    for x in x0..(x0 + w).min(self.size.0) {
                        self.canvas.put_pixel(x, y, image::Rgba([0; 4]));
                    }
                }
            }
            Some((3, _, Some(c))) => self.canvas = c,
            _ => {}
        }
        let b = self.b.clone();
        let (mut delay, mut disposal, mut clear) = (0u16, 0u8, None);
        loop {
            let i = self.at;
            match *b.get(i)? {
                0x21 => {
                    if b.get(i + 1) == Some(&0xf9) && b.get(i + 2) == Some(&4) {
                        let g = b.get(i + 3..i + 7)?;
                        disposal = (g[0] >> 2) & 7;
                        delay = u16::from_le_bytes([g[1], g[2]]);
                        clear = (g[0] & 1 != 0).then_some(g[3]);
                    }
                    self.at = blocks_end(&b, i + 2)?;
                }
                0x2c => {
                    let d = b.get(i + 1..i + 10)?;
                    let [x0, y0, w, h] = [0, 2, 4, 6].map(|k| u16::from_le_bytes([d[k], d[k + 1]]) as u32);
                    let p = d[8];
                    let mut j = i + 10;
                    let table = if p & 0x80 != 0 {
                        let n = 3 << ((p & 7) + 1);
                        j += n;
                        b.get(j - n..j)?
                    } else {
                        let (k, n) = self.gct?;
                        b.get(k..k + n)?
                    };
                    let min = *b.get(j)?;
                    self.at = blocks_end(&b, j + 1)?;
                    // (its codes, their sub-blocks joined)
                    let mut data = Vec::new();
                    let mut k = j + 1;
                    while let Some(&n) = b.get(k).filter(|n| **n > 0) {
                        data.extend_from_slice(b.get(k + 1..k + 1 + n as usize)?);
                        k += 1 + n as usize;
                    }
                    let px = unpack(min, &data, w as usize * h as usize)?;
                    // (interlaced: its rows in four passes — every 8th from 0, every 8th from 4, every 4th from 2, every 2nd from 1)
                    let rows: Vec<u32> = if p & 0x40 != 0 { [(0, 8), (4, 8), (2, 4), (1, 2)].iter().flat_map(|&(s, e)| (s..h).step_by(e)).collect() } else { (0..h).collect() };
                    let before = (disposal == 3).then(|| self.canvas.clone());
                    for (r, &y) in rows.iter().enumerate() {
                        for x in 0..w {
                            let c = px.get(r * w as usize + x as usize).copied().unwrap_or(0);
                            if Some(c) == clear || x0 + x >= self.size.0 || y0 + y >= self.size.1 {
                                continue;
                            }
                            let rgb = table.get(c as usize * 3..c as usize * 3 + 3).unwrap_or(&[0, 0, 0]);
                            self.canvas.put_pixel(x0 + x, y0 + y, image::Rgba([rgb[0], rgb[1], rgb[2], 255]));
                        }
                    }
                    self.after = Some((disposal, [x0, y0, w, h], before));
                    return Some((self.canvas.clone(), shown_for(delay as f64 * 10.)));
                }
                _ => return None,
            }
        }
    }
}

/// A frame's colour numbers unpacked from its codes (GIF's LZW: codes `min` + 1 bits wide at first, up to 12), `n` of
/// them (fewer, a broken one: the rest left clear).
fn unpack(min: u8, data: &[u8], n: usize) -> Option<Vec<u8>> {
    if !(1..=11).contains(&min) {
        return None;
    }
    let (clear, end) = (1usize << min, (1usize << min) + 1);
    let (mut pre, mut last, mut first, mut len) = (vec![0u16; 4096], vec![0u8; 4096], vec![0u8; 4096], vec![0u16; 4096]);
    for c in 0..clear {
        (last[c], first[c], len[c]) = (c as u8, c as u8, 1);
    }
    let (mut width, mut next, mut prev) = (min as u32 + 1, end + 1, None::<usize>);
    let (mut acc, mut bits, mut i) = (0u32, 0u32, 0usize);
    let mut out = Vec::with_capacity(n);
    while out.len() < n {
        while bits < width && i < data.len() {
            acc |= (data[i] as u32) << bits;
            bits += 8;
            i += 1;
        }
        if bits < width {
            break;
        }
        let c = (acc & ((1 << width) - 1)) as usize;
        acc >>= width;
        bits -= width;
        if c == clear {
            (width, next, prev) = (min as u32 + 1, end + 1, None);
            continue;
        }
        if c == end {
            break;
        }
        if let Some(p) = prev {
            let k = match c {
                c if c < next => first[c],
                c if c == next => first[p],
                _ => break,
            };
            if next < 4096 {
                (pre[next], last[next], first[next], len[next]) = (p as u16, k, first[p], len[p] + 1);
                next += 1;
                if next == 1 << width && width < 12 {
                    width += 1;
                }
            }
        } else if c >= clear {
            break;
        }
        // (the code's letters, from its last back)
        let start = out.len();
        out.resize(start + len[c] as usize, 0);
        let mut k = c;
        for j in (start..out.len()).rev() {
            out[j] = last[k];
            k = pre[k] as usize;
        }
        prev = Some(c);
    }
    out.truncate(n);
    out.resize(n, 0);
    Some(out)
}

#[cfg(test)]
mod tests {
    // the tests' moving GIF: its frames, their size and times, its plays; a still one's one frame; not a GIF: none
    #[test]
    fn a_gif_read_without_windows() {
        let b: std::sync::Arc<[u8]> = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/pic-moving.gif")).unwrap().into();
        let r = super::reel(&b, 4096, false).expect("it moves");
        assert_eq!((r.n, r.plays), (5, 0), "5 frames, for ever");
        assert!(r.n > 1, "{}", r.n);
        let frames: Vec<_> = r.frames.collect();
        assert_eq!(frames.len(), r.n);
        let (w, h) = frames[0].0.dimensions();
        assert!(w > 0 && h > 0 && frames.iter().all(|f| f.0.dimensions() == (w, h) && f.1 > 0.));
        assert!(frames[0].0.pixels().any(|p| p[3] == 255), "a picture in it");
        assert!(frames.windows(2).any(|f| f[0].0 != f[1].0), "it moves");
        assert!(super::reel(&b, w.max(h) - 1, false).is_none(), "bigger than asked: none");
        assert!(super::reel(&std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/pic-qr.png")).unwrap().into(), 4096, true).is_none());
        // (a still one, as Pillow writes it: 2 × 2, red and blue, its codes 9 bits wide)
        let still: &[u8] = &[
            71, 73, 70, 56, 55, 97, 2, 0, 2, 0, 129, 0, 0, 255, 0, 0, 0, 0, 255, 0, 0, 0, 0, 0, 0, //
            44, 0, 0, 0, 0, 2, 0, 2, 0, 0, 8, 7, 0, 1, 4, 8, 0, 32, 32, 0, 59,
        ];
        let r = super::reel(&still.into(), 4096, true).expect("a still one, asked for");
        let f: Vec<_> = r.frames.collect();
        assert_eq!(f.len(), 1);
        assert_eq!(f[0].0.get_pixel(0, 0).0, [255, 0, 0, 255]);
        assert_eq!(f[0].0.get_pixel(1, 0).0, [0, 0, 255, 255]);
        assert_eq!(f[0].0.get_pixel(0, 1).0, [0, 0, 255, 255]);
        assert_eq!(f[0].0.get_pixel(1, 1).0, [255, 0, 0, 255]);
        assert!(super::reel(&still.into(), 4096, false).is_none(), "still: no reel unasked");
    }
}
