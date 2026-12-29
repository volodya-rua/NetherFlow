// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// The app's own typefaces, as the app ships them (fonts/*.woff2, each family in its scripts' own files): a WOFF2 file
// opened into the plain font the text engine reads (woff2: the tables unpacked by Brotli, the outlines and their
// widths put back from WOFF2's own packing of them), and each family handed to egui with its scripts' files in order.
// Every other script falls to the system's own fonts (eframe's system_fonts: Nirmala UI, Segoe UI Emoji…).
// And the lyrics' typefaces (Settings › Lyrics font): the page's 32 pairs, each with its faces for India's scripts and
// Arabic's, opened only as they're first drawn (see the lyrics' part below).
use eframe::egui::text::{LayoutJob, TextFormat};
use eframe::egui::{self, Color32, FontData, FontDefinitions, FontFamily, FontId, Painter, Rect};
use eframe::epaint::text::{FontInsert, FontProvider, FontTweak, VariationCoords};
use std::sync::atomic::{AtomicBool, AtomicU16, AtomicU32, AtomicU64, AtomicU8, AtomicUsize, Ordering::Relaxed};
use std::sync::{Arc, Mutex, OnceLock};

struct Rd<'a> {
    b: &'a [u8],
    p: usize,
}

impl<'a> Rd<'a> {
    fn new(b: &'a [u8]) -> Self {
        Self { b, p: 0 }
    }
    fn bytes(&mut self, n: usize) -> Result<&'a [u8], String> {
        let s = self.b.get(self.p..self.p + n).ok_or("cut short")?;
        self.p += n;
        Ok(s)
    }
    fn u8(&mut self) -> Result<u8, String> {
        Ok(self.bytes(1)?[0])
    }
    fn u16(&mut self) -> Result<u16, String> {
        let s = self.bytes(2)?;
        Ok(u16::from_be_bytes([s[0], s[1]]))
    }
    fn i16(&mut self) -> Result<i16, String> {
        Ok(self.u16()? as i16)
    }
    fn u32(&mut self) -> Result<u32, String> {
        let s = self.bytes(4)?;
        Ok(u32::from_be_bytes([s[0], s[1], s[2], s[3]]))
    }
    // (WOFF2's own numbers: UIntBase128, 255UInt16)
    fn base128(&mut self) -> Result<u32, String> {
        let mut v = 0u32;
        for i in 0..5 {
            let b = self.u8()?;
            if (i == 0 && b == 0x80) || v & 0xFE00_0000 != 0 {
                return Err("a bad number".into());
            }
            v = (v << 7) | (b & 0x7F) as u32;
            if b & 0x80 == 0 {
                return Ok(v);
            }
        }
        Err("a bad number".into())
    }
    fn u255(&mut self) -> Result<u16, String> {
        Ok(match self.u8()? {
            253 => self.u16()?,
            255 => self.u8()? as u16 + 253,
            254 => self.u8()? as u16 + 506,
            c => c as u16,
        })
    }
}

const TAGS: [&[u8; 4]; 63] = [
    b"cmap", b"head", b"hhea", b"hmtx", b"maxp", b"name", b"OS/2", b"post", b"cvt ", b"fpgm", b"glyf", b"loca", b"prep", b"CFF ", b"VORG", b"EBDT", b"EBLC", b"gasp", b"hdmx",
    b"kern", b"LTSH", b"PCLT", b"VDMX", b"vhea", b"vmtx", b"BASE", b"GDEF", b"GPOS", b"GSUB", b"EBSC", b"JSTF", b"MATH", b"CBDT", b"CBLC", b"COLR", b"CPAL", b"SVG ", b"sbix",
    b"acnt", b"avar", b"bdat", b"bloc", b"bsln", b"cvar", b"fdsc", b"feat", b"fmtx", b"fvar", b"gvar", b"hsty", b"just", b"lcar", b"mort", b"morx", b"opbd", b"prop", b"trak",
    b"Zapf", b"Silf", b"Glat", b"Gloc", b"Feat", b"Sill",
];

/// A WOFF2 file as the plain font (TrueType / OpenType) it packs.
pub fn woff2(data: &[u8]) -> Result<Vec<u8>, String> {
    let mut r = Rd::new(data);
    if r.u32()? != 0x774F_4632 {
        return Err("not WOFF2".into());
    }
    let flavor = r.u32()?;
    if flavor == 0x7474_6366 {
        return Err("a collection".into());
    }
    r.u32()?;
    let n = r.u16()? as usize;
    r.u16()?;
    r.u32()?;
    let packed = r.u32()? as usize;
    r.bytes(24)?; // (its version; the metadata's and the private block's places)
    // (each table: its tag, its length, and its length as packed when WOFF2 packed it its own way)
    let mut dir: Vec<([u8; 4], usize, Option<usize>)> = Vec::with_capacity(n);
    for _ in 0..n {
        let f = r.u8()?;
        let tag: [u8; 4] = if f & 63 == 63 { r.bytes(4)?.try_into().unwrap() } else { *TAGS[(f & 63) as usize] };
        let orig = r.base128()? as usize;
        let own = if &tag == b"glyf" || &tag == b"loca" { f >> 6 == 0 } else { f >> 6 != 0 };
        dir.push((tag, orig, if own { Some(r.base128()? as usize) } else { None }));
    }
    let mut raw = Vec::new();
    brotli_decompressor::BrotliDecompress(&mut r.bytes(packed)?, &mut raw).map_err(|e| e.to_string())?;
    let mut at = 0;
    let mut parts: Vec<([u8; 4], &[u8], bool)> = Vec::with_capacity(n);
    for (tag, orig, own) in &dir {
        let len = own.unwrap_or(*orig);
        parts.push((*tag, raw.get(at..at + len).ok_or("cut short")?, own.is_some()));
        at += len;
    }
    let find = |t: &[u8; 4]| parts.iter().find(|p| &p.0 == t).map(|p| p.1);
    let mut out: Vec<([u8; 4], Vec<u8>)> = Vec::with_capacity(n);
    let mut xmins: Vec<i16> = Vec::new();
    // the outlines first: the widths' packing leans on them
    let mut loca = None;
    if let Some(p) = parts.iter().find(|p| &p.0 == b"glyf" && p.2) {
        let (g, l, x) = glyf(p.1)?;
        out.push((*b"glyf", g));
        loca = Some(l);
        xmins = x;
    }
    for (tag, d, own) in &parts {
        match tag {
            b"glyf" if *own => {}
            b"loca" if loca.is_some() => out.push((*tag, loca.take().unwrap())),
            b"hmtx" if *own => {
                let glyphs = find(b"maxp").and_then(|m| m.get(4..6)).map_or(0, |b| u16::from_be_bytes([b[0], b[1]]) as usize);
                let long = find(b"hhea").and_then(|m| m.get(34..36)).map_or(0, |b| u16::from_be_bytes([b[0], b[1]]) as usize);
                out.push((*tag, hmtx(d, glyphs, long, &xmins)?));
            }
            b"head" => {
                let mut h = d.to_vec();
                if h.len() >= 52 && xmins.len() > 0 {
                    h[50] = 0;
                    h[51] = 1; // (the outlines' places are written long, below)
                }
                out.push((*tag, h));
            }
            _ => out.push((*tag, d.to_vec())),
        }
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    // the plain font: its header, each table's line (tag, sum, place, length), the tables on 4-byte steps
    let n = out.len();
    let es = (n.max(1).ilog2()) as u16;
    let mut f = Vec::with_capacity(12 + n * 16 + out.iter().map(|t| t.1.len() + 3).sum::<usize>());
    f.extend(flavor.to_be_bytes());
    f.extend((n as u16).to_be_bytes());
    f.extend(((1u16 << es) * 16).to_be_bytes());
    f.extend(es.to_be_bytes());
    f.extend((n as u16 * 16 - (1u16 << es) * 16).to_be_bytes());
    let mut place = 12 + n * 16;
    for (tag, d) in &out {
        let sum = d.chunks(4).fold(0u32, |s, c| {
            let mut w = [0u8; 4];
            w[..c.len()].copy_from_slice(c);
            s.wrapping_add(u32::from_be_bytes(w))
        });
        f.extend(tag);
        f.extend(sum.to_be_bytes());
        f.extend((place as u32).to_be_bytes());
        f.extend((d.len() as u32).to_be_bytes());
        place += (d.len() + 3) & !3;
    }
    for (_, d) in &out {
        f.extend(d);
        f.resize((f.len() + 3) & !3, 0);
    }
    Ok(f)
}

// The outlines, put back from WOFF2's packing (seven streams: contours a glyph, points a contour, a flag a point, the
// points' steps, the composites, the boxes that were kept, the hinting): the glyf table, its loca (long), each glyph's
// left edge (the widths' packing wants it).
fn glyf(t: &[u8]) -> Result<(Vec<u8>, Vec<u8>, Vec<i16>), String> {
    let mut h = Rd::new(t);
    h.u16()?;
    let opts = h.u16()?;
    let n = h.u16()? as usize;
    h.u16()?;
    let mut sizes = [0usize; 7];
    for s in &mut sizes {
        *s = h.u32()? as usize;
    }
    let mut st: Vec<Rd> = Vec::with_capacity(7);
    for s in sizes {
        st.push(Rd::new(h.bytes(s)?));
    }
    let overlap: &[u8] = if opts & 1 != 0 { h.bytes((n + 7) >> 3)? } else { &[] };
    let [mut ncont, mut npts, mut flags, mut gl, mut comp, mut bbox, mut instr]: [Rd; 7] = st.try_into().map_err(|_| "streams")?;
    let bits = bbox.bytes(4 * ((n + 31) >> 5))?;
    let bit = |b: &[u8], i: usize| b.get(i >> 3).is_some_and(|v| v & (0x80 >> (i & 7)) != 0);
    let (mut out, mut loca, mut xmins) = (Vec::with_capacity(t.len() * 2), Vec::with_capacity(n * 4 + 4), Vec::with_capacity(n));
    let put = |o: &mut Vec<u8>, v: i16| o.extend(v.to_be_bytes());
    for i in 0..n {
        loca.extend((out.len() as u32).to_be_bytes());
        let nc = ncont.i16()?;
        let mut xmin = 0i16;
        if nc > 0 {
            let mut ends = Vec::with_capacity(nc as usize);
            let mut total = 0usize;
            for _ in 0..nc {
                total += npts.u255()? as usize;
                ends.push(total.wrapping_sub(1) as u16);
            }
            // the points: each a flag (on the curve or off it, and how its step is packed) and its step from the last
            let fl = flags.bytes(total)?;
            let mut pts = Vec::with_capacity(total);
            let (mut x, mut y) = (0i32, 0i32);
            for &f in fl {
                let on = f >> 7 == 0;
                let f = (f & 0x7F) as i32;
                let nb = if f < 84 { 1 } else if f < 120 { 2 } else if f < 124 { 3 } else { 4 };
                let b = gl.bytes(nb)?;
                let b = |k: usize| b[k] as i32;
                let sign = |fl: i32, v: i32| if fl & 1 != 0 { v } else { -v };
                let (dx, dy) = if f < 10 {
                    (0, sign(f, ((f & 14) << 7) + b(0)))
                } else if f < 20 {
                    (sign(f, (((f - 10) & 14) << 7) + b(0)), 0)
                } else if f < 84 {
                    let b0 = f - 20;
                    (sign(f, 1 + (b0 & 0x30) + (b(0) >> 4)), sign(f >> 1, 1 + ((b0 & 0x0c) << 2) + (b(0) & 0x0f)))
                } else if f < 120 {
                    let b0 = f - 84;
                    (sign(f, 1 + ((b0 / 12) << 8) + b(0)), sign(f >> 1, 1 + (((b0 % 12) >> 2) << 8) + b(1)))
                } else if f < 124 {
                    (sign(f, (b(0) << 4) + (b(1) >> 4)), sign(f >> 1, ((b(1) & 0x0f) << 8) + b(2)))
                } else {
                    (sign(f, (b(0) << 8) + b(1)), sign(f >> 1, (b(2) << 8) + b(3)))
                };
                x += dx;
                y += dy;
                pts.push((x, y, dx, dy, on));
            }
            let ilen = gl.u255()?;
            let ins = instr.bytes(ilen as usize)?;
            let bb = if bit(bits, i) {
                [bbox.i16()?, bbox.i16()?, bbox.i16()?, bbox.i16()?]
            } else if pts.is_empty() {
                [0; 4]
            } else {
                let f = |g: fn(&(i32, i32, i32, i32, bool)) -> i32, mx: bool| {
                    let it = pts.iter().map(g);
                    (if mx { it.max() } else { it.min() }).unwrap() as i16
                };
                [f(|p| p.0, false), f(|p| p.1, false), f(|p| p.0, true), f(|p| p.1, true)]
            };
            xmin = bb[0];
            put(&mut out, nc);
            for v in bb {
                put(&mut out, v);
            }
            for e in &ends {
                out.extend(e.to_be_bytes());
            }
            out.extend(ilen.to_be_bytes());
            out.extend(ins);
            // as TrueType has them: a flag a point, then every x step, then every y step (a byte where it fits)
            let (mut xs, mut ys) = (Vec::with_capacity(total * 2), Vec::with_capacity(total * 2));
            for (k, p) in pts.iter().enumerate() {
                let mut f = p.4 as u8;
                if k == 0 && bit(overlap, i) {
                    f |= 0x40;
                }
                for (d, short, same, o) in [(p.2, 0x02u8, 0x10u8, &mut xs), (p.3, 0x04, 0x20, &mut ys)] {
                    if d == 0 {
                        f |= same;
                    } else if d.abs() < 256 {
                        f |= short | if d > 0 { same } else { 0 };
                        o.push(d.unsigned_abs() as u8);
                    } else {
                        o.extend((d as i16).to_be_bytes());
                    }
                }
                out.push(f);
            }
            out.extend(xs);
            out.extend(ys);
        } else if nc < 0 {
            // a composite: its parts copied as they are; its box always kept
            let from = comp.p;
            let mut hinted = false;
            loop {
                let f = comp.u16()?;
                comp.u16()?;
                let args = if f & 1 != 0 { 4 } else { 2 };
                let scale = if f & 8 != 0 { 2 } else if f & 0x40 != 0 { 4 } else if f & 0x80 != 0 { 8 } else { 0 };
                comp.bytes(args + scale)?;
                hinted |= f & 0x100 != 0;
                if f & 0x20 == 0 {
                    break;
                }
            }
            if !bit(bits, i) {
                return Err("a composite with no box".into());
            }
            let bb = [bbox.i16()?, bbox.i16()?, bbox.i16()?, bbox.i16()?];
            xmin = bb[0];
            put(&mut out, -1);
            for v in bb {
                put(&mut out, v);
            }
            out.extend(&comp.b[from..comp.p]);
            if hinted {
                let ilen = gl.u255()?;
                out.extend(ilen.to_be_bytes());
                out.extend(instr.bytes(ilen as usize)?);
            }
        }
        out.resize((out.len() + 3) & !3, 0);
        xmins.push(xmin);
    }
    loca.extend((out.len() as u32).to_be_bytes());
    Ok((out, loca, xmins))
}

// The widths, put back: the left bearings WOFF2 left out are the glyphs' own left edges
fn hmtx(t: &[u8], glyphs: usize, long: usize, xmins: &[i16]) -> Result<Vec<u8>, String> {
    let mut r = Rd::new(t);
    let f = r.u8()?;
    let mut adv = Vec::with_capacity(long);
    for _ in 0..long {
        adv.push(r.u16()?);
    }
    let mut lsb = Vec::with_capacity(glyphs);
    for i in 0..glyphs {
        let kept = f & if i < long { 1 } else { 2 } == 0;
        lsb.push(if kept { r.i16()? } else { xmins.get(i).copied().unwrap_or(0) });
    }
    let mut out = Vec::with_capacity(glyphs * 2 + long * 2);
    for i in 0..glyphs {
        if i < long {
            out.extend(adv[i].to_be_bytes());
        }
        out.extend(lsb[i].to_be_bytes());
    }
    Ok(out)
}

// The faces the screens are drawn in, built into the app (the first look's: Anton, Instrument Serif, Martian Mono; and
// Inter for home's cards — each SIL Open Font License), a family a role: its Latin file, then its other scripts'.
const FACES: &[(&str, &[&str])] = &[
    ("poster", &["Anton-400-latin.woff2", "Anton-400-latin-ext.woff2", "Anton-400-vietnamese.woff2"]),
    ("serif", &["InstrumentSerif-400-latin.woff2", "InstrumentSerif-400-latin-ext.woff2"]),
    ("serif-i", &["InstrumentSerif-400i-latin.woff2", "InstrumentSerif-400i-latin-ext.woff2"]),
    // (one file for every weight: the text asks for 300 or 500 — ui.rs)
    ("mono", &["MartianMono-latin.woff2", "MartianMono-latin-ext.woff2", "MartianMono-cyrillic.woff2", "MartianMono-cyrillic-ext.woff2"]),
    // (home's cards: a plain bold sans for a card's name, its 500 for the line under it — the user's word, 13 Dec)
    ("sans", &["Inter-500-latin.woff2", "Inter-500-latin-ext.woff2"]),
    ("sans-b", &["Inter-700-latin.woff2", "Inter-700-latin-ext.woff2"]),
];

// Windows' own fonts (Android: the phone's own, its emoji and signs among them)
fn win_fonts() -> std::path::PathBuf {
    #[cfg(target_os = "android")]
    return "/system/fonts".into();
    #[cfg(not(target_os = "android"))]
    std::path::PathBuf::from(std::env::var_os("WINDIR").unwrap_or_default()).join("Fonts")
}

// Windows' own emoji and signs (Segoe UI Emoji's 12 MB, Symbol's 2.4) given to egui as the files themselves, mapped
// read-only as Windows shares them, not read into the app's own memory: the same bytes, kept while the app runs (each
// file mapped once: install comes again as a theme's faces change)
fn mapped(path: &std::path::Path) -> Option<&'static [u8]> {
    static DONE: std::sync::Mutex<Vec<(std::path::PathBuf, &'static [u8])>> = std::sync::Mutex::new(Vec::new());
    let mut done = DONE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, b)) = done.iter().find(|(p, _)| p == path) {
        return Some(b);
    }
    #[cfg(windows)]
    let b = unsafe {
        use windows::Win32::Foundation::{CloseHandle, GENERIC_READ};
        use windows::Win32::Storage::FileSystem::{CreateFileW, GetFileSizeEx, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_READ, OPEN_EXISTING};
        use windows::Win32::System::Memory::{CreateFileMappingW, MapViewOfFile, FILE_MAP_READ, PAGE_READONLY};
        let file = CreateFileW(&windows::core::HSTRING::from(path.as_os_str()), GENERIC_READ.0, FILE_SHARE_READ, None, OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL, None).ok()?;
        let mut size = 0i64;
        let map = (GetFileSizeEx(file, &mut size).is_ok() && size > 0).then(|| CreateFileMappingW(file, None, PAGE_READONLY, 0, 0, windows::core::PCWSTR::null()).ok()).flatten();
        let _ = CloseHandle(file);
        let map = map?;
        let view = MapViewOfFile(map, FILE_MAP_READ, 0, 0, 0);
        let _ = CloseHandle(map); // (the view keeps it)
        if view.Value.is_null() {
            return None;
        }
        std::slice::from_raw_parts(view.Value as *const u8, size as usize)
    };
    // (elsewhere — the phone's colour emoji is megabytes — mapped too: SAFETY: the system's own file, only read)
    #[cfg(not(windows))]
    let b: &'static [u8] = &**Box::leak(Box::new(unsafe { memmap2::Mmap::map(&std::fs::File::open(path).ok()?) }.ok()?));
    done.push((path.to_path_buf(), b));
    pin(b);
    Some(b)
}

// Font bytes kept as long as the app runs (the files mapped above and below): DirectWrite draws their letters from them
// where they are, not from a copy of its own (dwrite.rs)
static PINNED: Mutex<Vec<(usize, usize)>> = Mutex::new(Vec::new());
fn pin(b: &'static [u8]) {
    PINNED.lock().unwrap_or_else(|e| e.into_inner()).push((b.as_ptr() as usize, b.len()));
}
pub(crate) fn pinned(b: &[u8]) -> bool {
    let (at, n) = (b.as_ptr() as usize, b.len());
    PINNED.lock().unwrap_or_else(|e| e.into_inner()).iter().any(|&(p, len)| at >= p && at + n <= p + len)
}

// The user's face's file mapped, each page its own copy only as it's changed — no_emoji's few —, once (install comes
// again): a 21 MB SF Pro read whole was 21 MB of the app's memory; mapped, only the letters drawn are read in, and Windows
// can let them go. SAFETY: the user's own file, never written through: changes stay in this copy; Windows keeps it from
// being changed or deleted while the app runs, as emoji.ttf (read_emoji)
fn mapped_own(path: &std::path::Path) -> Option<&'static [u8]> {
    static DONE: Mutex<Vec<(std::path::PathBuf, &'static [u8])>> = Mutex::new(Vec::new());
    let mut done = DONE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, b)) = done.iter().find(|(p, _)| p == path) {
        return Some(b);
    }
    let file = std::fs::File::open(path).ok()?;
    let mut map = unsafe { memmap2::MmapOptions::new().map_copy(&file) }.map_err(|e| eprintln!("font {}: {e}", path.display())).ok()?;
    no_emoji(&mut map);
    let b: &'static [u8] = &**Box::leak(Box::new(map));
    done.push((path.to_path_buf(), b));
    pin(b);
    Some(b)
}

// FACES' files unpacked, one after another: made ahead of install by the start (ahead), else by it
type Unpacked = Vec<Result<Vec<u8>, String>>;
static AHEAD: Mutex<Option<Unpacked>> = Mutex::new(None);
fn unpack() -> Unpacked {
    FACES.iter().flat_map(|f| f.1).map(|f| file(f).ok_or_else(|| "not built in".to_string()).and_then(woff2)).collect()
}

/// What install takes that needs no window, made ahead of it (main.rs: Kept): the app's own faces unpacked, the user's
/// own mapped (kept so: mapped_own).
pub fn ahead(profile: Option<&std::path::Path>) {
    let made = unpack();
    *AHEAD.lock().unwrap_or_else(|e| e.into_inner()) = Some(made);
    if let Some(p) = profile {
        read_ui(&p.join("fonts"));
    }
}

/// The app's faces given to egui: "poster", "serif", "serif-i", "mono" (the text everywhere); and the lyrics' pairs,
/// found by egui as each is first drawn (Lyrics, below). With the user's own fonts in the profile's fonts folder (see
/// own, below), theirs in their place.
pub fn install(ctx: &egui::Context, profile: Option<&std::path::Path>) {
    let mut f = FontDefinitions::default();
    let mut base = f.families[&FontFamily::Proportional].clone(); // (egui's own, last: a face with every sign)
    let dir = profile.map(|p| p.join("fonts"));
    if let Some(d) = &dir {
        let _ = DIR.set(d.clone()); // (the user's own lyrics fonts: own_k)
    }
    // (the user's emoji font, before Windows' own: every emoji theirs, and one theirs lacks Windows' — the one chosen in
    // Settings › Emoji font, else their hand-placed emoji.ttf)
    let hand = dir.as_deref().and_then(read_emoji);
    if let Some(h) = &hand {
        let _ = OWN_EMOJI.set(h.clone());
    }
    let kept = {
        let mut now = EMOJI_NOW.lock().unwrap_or_else(|e| e.into_inner());
        let kept = emoji_file(&now).and_then(|p| emoji_open(&p).ok());
        if kept.is_none() {
            now.clear(); // (gone or broken: the app's own, nothing said, the store's value kept)
        }
        kept
    };
    if let Some(e) = kept.or(hand) {
        f.font_data.insert("own-emoji".into(), Arc::new(e.clone()));
        base.push("own-emoji".into());
        *EMOJI.lock().unwrap_or_else(|e| e.into_inner()) = Some(e);
    }
    // (after them, Windows' own for emoji and for signs — ✦ ★ ♪ — as a browser falls back to there: the emoji first, so
    // an emoji is never taken from the signs' plain drawings. Every other script: found by the system as it's met)
    let win = win_fonts();
    #[cfg(not(target_os = "android"))]
    let sys = ["seguiemj.ttf", "seguisym.ttf"];
    // (Android: its own colour emoji, their flags, and its signs — as its browser falls back to them)
    #[cfg(target_os = "android")]
    let sys = ["NotoColorEmoji.ttf", "NotoColorEmojiFlags.ttf", "NotoSansSymbols-Regular-Subsetted.ttf", "NotoSansSymbols-Regular-Subsetted2.ttf"];
    for file in sys {
        if let Some(b) = mapped(&win.join(file)) {
            f.font_data.insert(file.into(), Arc::new(FontData::from_static(b)));
            base.push(file.into());
        }
    }
    let made = AHEAD.lock().unwrap_or_else(|e| e.into_inner()).take();
    let mut made = made.unwrap_or_else(unpack).into_iter();
    for (role, files) in FACES {
        let mut fam = Vec::new();
        for (k, face) in made.by_ref().take(files.len()).enumerate() {
            match face {
                Ok(ttf) => {
                    let name = format!("{role}{k}");
                    f.font_data.insert(name.clone(), Arc::new(FontData::from_owned(ttf)));
                    fam.push(name);
                }
                Err(e) => eprintln!("font {role}{k}: {e}"),
            }
        }
        fam.extend(base.iter().cloned());
        if *role == "mono" {
            f.families.insert(FontFamily::Proportional, fam.clone());
            f.families.insert(FontFamily::Monospace, fam.clone());
        }
        f.families.insert(FontFamily::Name((*role).into()), fam);
    }
    let own = dir.as_deref().map(read_ui).unwrap_or_default();
    if !own.is_empty() {
        own_families(&mut f, &own, &base);
        let _ = OWN.set(own.iter().map(|o| o.2).collect());
    }
    *BASE.lock().unwrap_or_else(|e| e.into_inner()) = base.iter().filter_map(|n| Some((n.clone(), (**f.font_data.get(n)?).clone()))).collect();
    ctx.set_fonts(f);
    ctx.add_font_provider(Arc::new(Lyrics));
    let _ = CTX.set(ctx.clone());
    // The text's weight as the page's (Chromium on Windows): light letters on a dark page drawn fuller at their edges,
    // dark ones on a light page (Stickman's paper) as they come, as a fuller edge filled them in; set for egui's dark and
    // light style alike, so the app's text doesn't change with the system's theme, and again at each pass's start as the
    // theme changes. Measured on Settings beside the current app: its ink 310/201/194, egui's dark default 267/182/171
    // (thin, its 1-px stems looking like a pixel font), 0.45 286/190/178, 0.35 312/205/190. (Sub-pixel binning stays
    // on: the page places letters between pixels too, its spacing even; off, a mono line's letters fall 7 and 8 px apart.)
    weight(ctx);
    track(ctx);
    ctx.on_begin_pass("text weight", Arc::new(|ui| weight(ui.ctx())));
}

// The font atlas's rebuilds: egui starts its picture of letters over when it's full or the text's weight changes (a theme
// of dark ink on a light page put on or off, above) — every galley laid out before then points into the old picture,
// drawn as broken blocks. egui forgets its own; anything kept across frames keys itself by this (lyrics/anim/scroll.rs).
// Kept per context (how full the atlas was as the last pass ended, and how many new ones so far): the atlas only fills
// up, so a pass starting emptier than the last one ended has a new one — even right after another (a pass that drew
// text ends fuller than a new atlas starts).
fn track(ctx: &egui::Context) {
    let id = egui::Id::unique("font atlas");
    ctx.on_begin_pass("font atlas", Arc::new(move |ui| {
        let f = ui.ctx().fonts(|f| f.font_atlas_fill_ratio());
        ui.ctx().data_mut(|d| {
            let (end, n) = d.get_temp::<(f32, u32)>(id).unwrap_or_default();
            if f < end {
                d.insert_temp(id, (f, n + 1));
            }
        });
    }));
    ctx.on_end_pass("font atlas", Arc::new(move |ui| {
        let f = ui.ctx().fonts(|f| f.font_atlas_fill_ratio());
        ui.ctx().data_mut(|d| d.get_temp_mut_or_default::<(f32, u32)>(id).0 = f);
    }));
}

/// How many times this context's font atlas has been started over: a galley kept from before another one is stale.
pub fn atlas(ctx: &egui::Context) -> u32 {
    ctx.data(|d| d.get_temp::<(f32, u32)>(egui::Id::unique("font atlas"))).map_or(0, |x| x.1)
}

#[cfg(test)]
mod atlas_rebuilt {
    // the same text, pass by pass: the letters' picture after each (growth, more scripts, a new one, a fill) — its
    // hash written where NF_ATLAS_OUT says, to set beside another build's
    #[test]
    fn the_letters_pixels() {
        use eframe::egui::{self, TextureId};
        use eframe::{egui_wgpu, wgpu};
        // (first as a whole picture kept in memory, no card: what the card then has to hold)
        let ctx = egui::Context::default();
        let mut kept = vec![];
        let mut out = String::new();
        for pass in 0..PASSES {
            let _ = ctx.run_ui(Default::default(), |ui| lay(ui, pass));
            let img = ctx.fonts(|f| f.image());
            out += &format!("{pass} {:?} {:016x}\n", img.size, hash(&img));
            kept.push(img);
        }
        if let Some(p) = std::env::var_os("NF_ATLAS_OUT") {
            std::fs::write(p, out).unwrap();
        }
        // (then with the card the only whole copy)
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor { backends: wgpu::Backends::PRIMARY, ..wgpu::InstanceDescriptor::new_without_display_handle() });
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions { power_preference: wgpu::PowerPreference::HighPerformance, force_fallback_adapter: false, compatible_surface: None, apply_limit_buckets: false })).unwrap();
        let (device, queue) = pollster::block_on(adapter.request_device(&Default::default())).unwrap();
        let mut r = egui_wgpu::Renderer::new(&device, wgpu::TextureFormat::Rgba8Unorm, Default::default());
        let card = r.atlas_reader(&device, &queue);
        egui::epaint::read_card_with(r.atlas_reader(&device, &queue));
        // (frames painted at once, a few left waiting; a look that keeps the picture from the 9th pass)
        for (late, keep) in [(1, usize::MAX), (3, usize::MAX), (1, 9), (2, 20)] {
            let ctx = egui::Context::default();
            let mut waiting = egui::TexturesDelta::default();
            let (mut grown, mut anew) = (0, 0);
            for pass in 0..PASSES {
                let out = ctx.run_ui(Default::default(), |ui| lay(ui, pass));
                for (_, list) in &out.textures_delta.set {
                    grown += list.iter().filter(|d| matches!(d.texture, Some((_, true)))).count();
                    anew += list.iter().filter(|d| matches!(d.texture, Some((_, false)))).count();
                }
                waiting.append(out.textures_delta);
                // (read while it may not be on the card yet)
                assert!(ctx.fonts(|f| f.image()) == kept[pass], "before painting, pass {pass} late {late}");
                if pass >= keep {
                    assert!(ctx.fonts_mut(|f| *f.atlas() == kept[pass]), "kept, pass {pass}");
                }
                if pass % late == 0 || pass == PASSES - 1 {
                    for (id, list) in waiting.set.drain() {
                        for delta in list {
                            r.update_texture(&device, &queue, id, &delta);
                        }
                    }
                    waiting.clear();
                    let on_card = card().unwrap();
                    assert!(on_card == kept[pass], "the card, pass {pass} late {late}: {:?} / {:?}", on_card.size, kept[pass].size);
                    assert!(ctx.fonts(|f| f.image()) == kept[pass], "read back, pass {pass}");
                    // (from another thread, as a story's picture is made: story.rs)
                    let other = ctx.clone();
                    assert!(std::thread::spawn(move || other.fonts(|f| f.image())).join().unwrap() == kept[pass], "on another thread, pass {pass}");
                }
            }
            assert!(grown >= 3 && anew >= 2, "grown {grown}, anew {anew} (late {late})");
            assert!(r.texture(&TextureId::default()).is_some());
        }
    }

    // (while a look reads its letters' shapes — NFF: KEEP_WHOLE —, the atlas keeps its whole picture as it did before the
    // card held the only copy: the look never waits for the card to read it back, and reads the same letters)
    #[test]
    fn a_look_that_reads_letters_never_waits_for_the_card() {
        use eframe::egui;
        use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
        static READS: AtomicUsize = AtomicUsize::new(0);
        let ctx = egui::Context::default();
        let mut kept = vec![];
        for pass in 0..PASSES {
            let _ = ctx.run_ui(Default::default(), |ui| lay(ui, pass));
            kept.push(ctx.fonts(|f| f.image()));
        }
        egui::epaint::read_card_with(|| {
            READS.fetch_add(1, Relaxed);
            None
        });
        egui::epaint::KEEP_WHOLE.store(true, Relaxed);
        let ctx = egui::Context::default();
        for pass in 0..PASSES {
            let _ = ctx.run_ui(Default::default(), |ui| lay(ui, pass));
            if pass >= 9 {
                assert!(ctx.fonts_mut(|f| *f.atlas() == kept[pass]), "pass {pass}");
            }
        }
        egui::epaint::KEEP_WHOLE.store(false, Relaxed);
        assert_eq!(READS.load(Relaxed), 0, "read back from the card");
    }

    const PASSES: usize = 24;

    fn lay(ui: &mut eframe::egui::Ui, pass: usize) {
        use eframe::egui::{Color32, FontId};
        let words = ["The words of a song, laid out once", "ABCDEFGHIJKLMNOPQRSTUVWXYZ 0123456789", "abcdefghijklmnopqrstuvwxyz !?&@#%()", "Ünïcödé ĞğŞş ΑΒΓΔαβγδ АБВГабвг ♪♫"];
        // (a line or two each pass, then the big ones: growth, and at the end more than 80% full, so it starts over)
        for k in 0..1 + pass % 3 {
            let size = 9. + (pass * 7 + k * 3) as f32 + if pass > 11 { (pass - 11) as f32 * 14. } else { 0. };
            ui.painter().layout_no_wrap(words[(pass + k) % words.len()].into(), FontId::proportional(size), Color32::WHITE);
        }
        if pass >= 18 {
            for i in 0..8 {
                ui.painter().layout_no_wrap(words[i % words.len()].into(), FontId::monospace(150. + (pass * 9 + i * 5) as f32), Color32::WHITE);
            }
        }
    }

    fn hash(img: &eframe::egui::ColorImage) -> u64 {
        img.pixels.iter().fold(0xcbf29ce484222325u64, |h, p| p.to_array().iter().fold(h, |h, b| (h ^ *b as u64).wrapping_mul(0x100000001b3)))
    }

    // a tall atlas whose letters have left the screen is started over small (vendor/epaint SHRINK)
    #[test]
    fn a_tall_atlas_is_let_go() {
        use eframe::egui;
        let ctx = egui::Context::default();
        let pass = |sizes: u32| {
            let _ = ctx.run_ui(Default::default(), |ui| {
                for i in 0..sizes {
                    ui.painter().layout_no_wrap("ABCDEFGHIJKLMNOPQRSTUVWXYZ".into(), egui::FontId::proportional(100. + i as f32), egui::Color32::WHITE);
                }
            });
        };
        pass(14);
        assert!(ctx.fonts(|f| f.font_image_size())[1] > 1024, "tall: {:?}", ctx.fonts(|f| (f.font_image_size(), f.font_atlas_fill_ratio())));
        egui::epaint::SHRINK.store(true, std::sync::atomic::Ordering::Relaxed);
        pass(0);
        assert!(ctx.fonts(|f| f.font_image_size())[1] <= 1024);
    }

    // the text's weight changed (a theme put on or off): the next pass's atlas is a new one, and it's counted — also
    // when it's changed back in the very next pass
    #[test]
    fn a_new_atlas_is_counted() {
        let ctx = eframe::egui::Context::default();
        super::track(&ctx);
        let lay = |ctx: &eframe::egui::Context| {
            let _ = ctx.run_ui(Default::default(), |ui| {
                ui.painter().layout_no_wrap("The words of a song, laid out once".into(), eframe::egui::FontId::proportional(64.), eframe::egui::Color32::WHITE);
            });
        };
        let ink = |ctx: &eframe::egui::Context, paper: bool| ctx.all_styles_mut(|s| s.visuals.text_options.color_transfer_function = crate::dwrite::transfer(paper));
        lay(&ctx);
        lay(&ctx);
        let before = super::atlas(&ctx);
        lay(&ctx);
        assert_eq!(super::atlas(&ctx), before, "the same atlas, no rebuild");
        ink(&ctx, true);
        lay(&ctx);
        assert_eq!(super::atlas(&ctx), before + 1, "a new atlas wasn't counted");
        ink(&ctx, false);
        lay(&ctx);
        assert_eq!(super::atlas(&ctx), before + 2, "a new atlas right after another wasn't counted");
    }
}

// ---------- the user's own fonts: <profile>\fonts\ (install) ----------
// Theirs, never the app's — nothing of them is built in or shipped: emoji.ttf, a colour font of pictures (CBDT or sbix)
// every emoji is drawn from; and ui-*.ttf or .otf, a face in one file or several (weights, italics) for the app's own
// words in every theme — all of them but the lyrics' and Sing's sung words. Neither there: the app as it is.

// A file of the user's face: its weights (a variable file's range) and whether it's italic
#[derive(Clone, Copy, Debug, PartialEq)]
struct Own {
    lo: f32,
    hi: f32,
    italic: bool,
}

static OWN_EMOJI: OnceLock<FontData> = OnceLock::new(); // (the hand-placed emoji.ttf: the app's own emoji then)
static EMOJI: Mutex<Option<FontData>> = Mutex::new(None); // (the user's emoji font in use: OWN_EMOJI's or a chosen one)
static EMOJI_GEN: AtomicU32 = AtomicU32::new(0);
static OWN: OnceLock<Vec<Own>> = OnceLock::new(); // (the user's face: each file a family, "own <k>" — own_families)

/// The emoji font in use when it's the user's (Settings › Emoji font's, else their hand-placed emoji.ttf) — Extreme
/// lyrics' emoji: extreme/emoji.rs, which reads emoji_gen to know it changed.
pub fn own_emoji() -> Option<FontData> {
    EMOJI.lock().unwrap_or_else(|e| e.into_inner()).clone() // (its bytes shared, not copied)
}

/// How many times the emoji font has changed this run (a picture made from the old one is stale).
pub fn emoji_gen() -> u32 {
    EMOJI_GEN.load(Relaxed)
}

// The emoji font in the folder, if it's one: mapped, not read in (Apple's is 256 MB; only the pictures drawn are read)
fn read_emoji(dir: &std::path::Path) -> Option<FontData> {
    use skrifa::raw::TableProvider;
    let path = dir.join("emoji.ttf");
    let file = std::fs::File::open(&path).ok()?;
    // SAFETY: the user's own file, only read. ponytail: read in place, it mustn't change while the app runs (Windows
    // keeps it from being changed or deleted); read it into memory if that's ever needed
    let map = unsafe { memmap2::Mmap::map(&file) }.map_err(|e| eprintln!("font {}: {e}", path.display())).ok()?;
    let data = FontData::from_blob(Arc::new(map), 0);
    let font = skrifa::FontRef::new(data.bytes()).map_err(|e| eprintln!("font {}: {e}", path.display())).ok()?;
    if font.cbdt().is_err() && font.sbix().is_err() {
        eprintln!("font {}: no colour pictures in it (CBDT or sbix)", path.display());
        return None;
    }
    Some(data)
}

// The user's face's files in the folder (ui-*.ttf, ui-*.otf), in their names' order, each with its weights and slant
fn read_ui(dir: &std::path::Path) -> Vec<(String, FontData, Own)> {
    use skrifa::MetadataProvider;
    let mut names: Vec<String> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    names.retain(|n| {
        let n = n.to_lowercase();
        n.starts_with("ui-") && (n.ends_with(".ttf") || n.ends_with(".otf"))
    });
    names.sort();
    names.into_iter().filter_map(|n| {
        let b = mapped_own(&dir.join(&n))?; // (mapped, not read in)
        let own = {
            let f = skrifa::FontRef::new(&b).map_err(|e| eprintln!("font {n}: {e}")).ok()?;
            let a = f.attributes();
            let (lo, hi) = f.axes().iter().find(|x| x.tag() == *b"wght").map_or((a.weight.value(), a.weight.value()), |x| (x.min_value(), x.max_value()));
            Own { lo, hi, italic: a.style != skrifa::attribute::Style::Normal }
        };
        Some((n, FontData::from_static(b), own))
    }).collect()
}

// A face's emoji-presentation signs (SF Pro's 😀) taken out of its characters, so the emoji font draws them as it draws
// every other emoji: each one's format 12 group pointed at glyph 0, which epaint takes for "not in this face".
// ponytail: a group of one sign alone (SF Pro's are); one inside a longer run stays the face's
fn no_emoji(font: &mut [u8]) {
    let u16_at = |b: &[u8], o: usize| b.get(o..o + 2).map(|b| u16::from_be_bytes([b[0], b[1]]) as usize);
    let u32_at = |b: &[u8], o: usize| b.get(o..o + 4).map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]) as usize);
    let Some(cmap) = (0..u16_at(font, 4).unwrap_or(0)).map(|i| 12 + 16 * i).find(|&r| font.get(r..r + 4) == Some(b"cmap")).and_then(|r| u32_at(font, r + 8)) else { return };
    for i in 0..u16_at(font, cmap + 2).unwrap_or(0) {
        let Some(sub) = u32_at(font, cmap + 8 + 8 * i).map(|o| cmap + o) else { return };
        if u16_at(font, sub) != Some(12) {
            continue;
        }
        for g in 0..u32_at(font, sub + 12).unwrap_or(0) {
            let at = sub + 16 + 12 * g;
            let (Some(a), Some(b)) = (u32_at(font, at), u32_at(font, at + 4)) else { break };
            if a == b && char::from_u32(a as u32).is_some_and(|c| eframe::epaint::text::has_emoji_presentation(c.encode_utf8(&mut [0; 4]))) {
                font[at + 8..at + 12].fill(0);
            }
        }
    }
}

// Which of the user's files draws a weight `w`, upright or italic: one of that slant if there's one, and of those the
// one with the weight in it, else the nearest as a browser picks (CSS: under 400 the lighter ones first, over 500 the
// heavier ones first, between them the heavier up to 500, then the lighter)
fn own_pick(files: &[Own], w: f32, italic: bool) -> usize {
    let slant = files.iter().any(|f| f.italic == italic);
    let key = |f: &Own| {
        let c = w.clamp(f.lo, f.hi); // (its weight nearest to w)
        let lighter = c < w;
        let rank = match () {
            _ if c == w => 0,
            _ if w < 400. => 1 + !lighter as u8,
            _ if w > 500. => 1 + lighter as u8,
            _ if !lighter && c <= 500. => 1,
            _ => 2 + !lighter as u8,
        };
        (slant && f.italic != italic, rank, (c - w).abs())
    };
    (0..files.len()).min_by(|&a, &b| {
        let (x, y) = (key(&files[a]), key(&files[b]));
        x.0.cmp(&y.0).then(x.1.cmp(&y.1)).then(x.2.total_cmp(&y.2))
    }).unwrap_or(0)
}

// The user's face in the families: a family a file ("own <k>": the words own() gives it, their weight set as they're
// drawn). Never in place of the app's own faces any more — the user's word, 15 Dec ("use the normal font again")
fn own_families(f: &mut FontDefinitions, own: &[(String, FontData, Own)], base: &[String]) {
    for (k, o) in own.iter().enumerate() {
        f.font_data.insert(format!("own {k}"), Arc::new(o.1.clone()));
        f.families.insert(FontFamily::Name(format!("own {k}").into()), std::iter::once(format!("own {k}")).chain(base.iter().cloned()).collect());
    }
}

/// The user's face for the player's artist line and the carry line under it alone (Txt.el "artist": screen.rs' alb — the
/// user's word, 15 Dec: those two kept as their face drew them, every other word in the app's own faces), when they've one:
/// at the weight the words ask for (the mono face's own; the poster's and serifs' bold and a little smaller), at the
/// optical size of their size; their size, colour, spacing and capitals kept.
pub fn own(t: &crate::ui::Txt, mut f: TextFormat) -> TextFormat {
    use crate::ui::Fam;
    let Some(files) = OWN.get() else { return f };
    if matches!(t.fam, Fam::Lyr(_)) || t.el != "artist" {
        return f;
    }
    let name = match &f.font_id.family {
        FontFamily::Name(n) => n.to_string(),
        _ => String::new(),
    };
    let asked = f.coords.as_ref().iter().rev().find(|c| c.0 == *b"wght").map(|c| c.1); // (the mono face's)
    let (k, w) = match t.fam {
        Fam::Mono | Fam::Sans => (1., t.w),
        Fam::Poster => (0.8, 700.),
        _ => (0.86, 700.),
    };
    let (size, w) = (f.font_id.size * k, asked.unwrap_or(w));
    let italic = name == "serif-i" || name.starts_with("face:1:"); // (a theme's italic face)
    f.font_id = FontId::new(size, FontFamily::Name(format!("own {}", own_pick(files, w, italic)).into()));
    f.extra_letter_spacing *= k;
    f.coords = VariationCoords::new([(b"wght", w), (b"opsz", size)]);
    f
}

// ---------- the lyrics' typefaces (Settings › Lyrics font: the page's FONT_PAIRS, fonts/pairs.css, fonts/scripts.css) ----------
// A pair: a big face for the sung line (and the line after it, the cover view's line, the stage's messages), and a
// second, in italic, for its accent word, the line before and the song's name (upright in the sheet of words to read
// along). Each face's other scripts come from its mood, so a Hindi or Tamil line keeps the pair's character: Tall bold
// and condensed, Wide bold and wide, Didone a high-contrast serif, Round, Fat, Soft (round and lighter), Script, Hand,
// Tech, Pixel, Antique (old print), Serif (with true italics) — a mood with no face of its own for a script takes the
// next one's (NEXT), till Tall or Serif, which have them all. After them Windows' Impact or Georgia, where the page's
// stacks end, then the faces every text has; a script none of them has (Odia, Sinhala) is the system's (Nirmala UI).
// All of it built in, and opened only as it's first drawn: a pair's files when one of its faces is, a script's when a
// line in it is — never at the start.

macro_rules! files {
    ($($f:literal),* $(,)?) => {
        /// Every face file built in (assets/fonts: the page's fonts/, as they are), by its name.
        const FILES: &[(&str, &[u8])] = &[$(($f, include_bytes!(concat!("../assets/fonts/", $f)))),*];
    };
}

fn file(name: &str) -> Option<&'static [u8]> {
    FILES.iter().find(|f| f.0 == name).map(|f| f.1)
}

/// A lyric line's script, for its faces and the room it gets (the page's scriptOf and its [data-sc] rules): India's
/// scripts and Sinhala, Arabic, and Urdu (Arabic's letters, with a hand of its own: Nastaliq).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sc {
    Deva,
    Beng,
    Guru,
    Gujr,
    Orya,
    Taml,
    Telu,
    Knda,
    Mlym,
    Sinh,
    Arab,
    Urdu,
}

const INDIC: [Sc; 10] = [Sc::Deva, Sc::Beng, Sc::Guru, Sc::Gujr, Sc::Orya, Sc::Taml, Sc::Telu, Sc::Knda, Sc::Mlym, Sc::Sinh]; // (their blocks: 128 each from U+0900)
const ALL: [Sc; 11] = [Sc::Deva, Sc::Beng, Sc::Guru, Sc::Gujr, Sc::Orya, Sc::Taml, Sc::Telu, Sc::Knda, Sc::Mlym, Sc::Sinh, Sc::Arab];

fn arabic(c: char) -> bool {
    matches!(c as u32, 0x600..=0x6FF | 0x750..=0x77F | 0x870..=0x8FF | 0xFB50..=0xFDFF | 0xFE70..=0xFEFF)
}

// (Urdu's own letters: it shares its block with Arabic)
fn urdu(c: char) -> bool {
    matches!(c, '\u{679}' | '\u{688}' | '\u{691}' | '\u{6BA}' | '\u{6BE}' | '\u{6C1}' | '\u{6D2}')
}

// a letter's script among India's and Sinhala's (a danda or a Vedic mark, shared by several, is none of them)
fn indic(c: char) -> Option<Sc> {
    let u = c as u32;
    matches!(u, 0x900..=0x950 | 0x953..=0x963 | 0x966..=0xDFF).then(|| INDIC[((u - 0x900) >> 7) as usize])
}

/// The line's script: Urdu's or Arabic's when it has their letters, else its first of India's or Sinhala's; None for
/// Latin and the rest.
pub fn script(t: &str) -> Option<Sc> {
    if t.is_ascii() {
        return None;
    }
    if t.chars().any(arabic) {
        return Some(if t.chars().any(urdu) { Sc::Urdu } else { Sc::Arab });
    }
    t.chars().find_map(indic)
}

/// Words read right to left (the page's dir, from the first letter: Hebrew's, Arabic's or their kin's).
pub fn rtl(t: &str) -> bool {
    !t.is_ascii() && t.chars().find(|c| c.is_alphabetic()).is_some_and(|c| matches!(c as u32, 0x590..=0x8FF | 0xFB1D..=0xFDFF | 0xFE70..=0xFEFF))
}

// every script in the words (a bit each): their faces, so a line in two scripts has each drawn in its own
fn scripts(t: &str) -> u16 {
    if t.is_ascii() {
        return 0;
    }
    let mut m = 0u16;
    for c in t.chars() {
        if let Some(s) = indic(c) {
            m |= 1 << s as u16;
        } else if arabic(c) {
            m |= 1 << Sc::Arab as u16;
        }
    }
    if m & 1 << Sc::Arab as u16 != 0 && t.chars().any(urdu) {
        m |= 1 << Sc::Urdu as u16;
    }
    m
}

/// The words' runs in a script with faces of its own (each drawn in its own, as chain() has them), in UTF-16 units (as
/// DirectWrite counts): each one's script, start and length — a mark, a joiner or a danda after a letter staying in its
/// run, a space or a Latin letter ending it; Arabic's letters Urdu's in a line with Urdu's own.
#[cfg_attr(not(windows), allow(dead_code))] // (the overlay's, on Windows alone)
pub fn runs(t: &str) -> Vec<(Sc, u32, u32)> {
    let ur = t.chars().any(urdu);
    let (mut out, mut at, mut open): (Vec<(Sc, u32, u32)>, u32, bool) = (vec![], 0, false);
    for c in t.chars() {
        let n = c.len_utf16() as u32;
        match (indic(c).or_else(|| arabic(c).then_some(if ur { Sc::Urdu } else { Sc::Arab })), out.last_mut()) {
            (Some(s), Some(r)) if open && r.0 == s => r.2 += n,
            (Some(s), _) => {
                out.push((s, at, n));
                open = true;
            }
            (None, Some(r)) if open && !c.is_ascii() && !c.is_whitespace() => r.2 += n,
            _ => open = false,
        }
        at += n;
    }
    out
}

/// Pair `k`'s face for each script (by Sc's place), as its sung lines have them (chain()'s, role 0): the faces the
/// lyrics overlay draws other scripts in (Overlay other scripts › The app's own); none where the app has none.
pub fn script_faces(k: usize) -> [Option<&'static str>; 12] {
    let mut out = [None; 12];
    for sc in ALL {
        out[sc as usize] = mood_face(pair_at(k).sc[0], sc, false);
    }
    out[Sc::Urdu as usize] = mood_face("Nastaliq", Sc::Urdu, false);
    out
}

/// A pair (the page's FONT_PAIRS): its name, its big face and its second (families of FAMS), the sung line's height
/// (ems), more room between its words (ws, ems: a face whose own space is narrow), lit tubes (glow), a script face that
/// is never in capitals (script), a colour font (colr), and its two faces' moods for the other scripts.
pub struct Pair {
    pub name: &'static str,
    big: &'static str,
    second: &'static str,
    pub lh: f32,
    pub ws: f32,
    pub glow: bool,
    pub script: bool,
    pub colr: Colr,
    sc: [&'static str; 2],
}

/// A colour face's colours (the page's colr): none, its own, the mood's two (Ab), or its own palette's each given the
/// mood's hue (Hue: those colours, as the page lists them).
#[derive(Clone, Copy, PartialEq)]
pub enum Colr {
    No,
    Own,
    Ab,
    Hue(&'static [u32]),
}

const fn pair(name: &'static str, big: &'static str, second: &'static str, lh: f32, sc: [&'static str; 2]) -> Pair {
    Pair { name, big, second, lh, ws: 0., glow: false, script: false, colr: Colr::No, sc }
}

/// The pairs, in the page's order (Settings › Lyrics font): Poster, the app's own, first.
pub const PAIRS: &[Pair] = &[
    pair("Poster", "Anton", "Instrument Serif", 1.02, ["Tall", "Serif"]),
    pair("Vogue", "Abril Fatface", "Playfair Display", 1.08, ["Didone", "Serif"]),
    Pair { glow: true, ..pair("Neon", "Tilt Neon", "Yellowtail", 1.08, ["Soft", "Script"]) },
    pair("Arcade", "Press Start 2P", "VT323", 1.3, ["Pixel", "Pixel"]),
    pair("Vinyl", "Rubik Vinyl", "DM Serif Display", 1.06, ["Round", "Serif"]),
    pair("Glitch", "Rubik Glitch", "Space Mono", 1.06, ["Round", "Tech"]),
    pair("Graffiti", "Sedgwick Ave Display", "Permanent Marker", 1.1, ["Hand", "Hand"]),
    pair("Cyber", "Orbitron", "Chakra Petch", 1.12, ["Tech", "Tech"]),
    pair("Wide", "Unbounded", "Cormorant Garamond", 1.1, ["Wide", "Serif"]),
    pair("Stencil", "Black Ops One", "Special Elite", 1.06, ["Tall", "Serif"]),
    pair("Bubble", "Bagel Fat One", "Pacifico", 1.08, ["Fat", "Script"]),
    pair("Melt", "Climate Crisis", "Libre Bodoni", 1.06, ["Wide", "Didone"]),
    pair("Gothic", "Pirata One", "IM Fell English", 1.04, ["Antique", "Serif"]),
    Pair { colr: Colr::Hue(&[0xffd214, 0xff552d, 0xff9b00, 0xff9123, 0xffd214, 0xffeb6e, 0xffd214, 0xffeb6e, 0xfffabe, 0xffffff]), ..pair("Voxel", "Nabla", "Instrument Serif", 1.12, ["Wide", "Serif"]) },
    Pair { colr: Colr::Ab, ..pair("Hype", "Bungee Spice", "Shrikhand", 1.06, ["Tall", "Fat"]) },
    Pair { colr: Colr::Hue(&[0x66357a, 0x3b171f, 0xb740af, 0xff306f, 0xa762ff, 0x9a8bc7, 0xff29f2, 0xff4db2, 0x9a8bc7]), ..pair("Glaze", "Kalnia Glaze", "Libre Bodoni", 1.06, ["Didone", "Didone"]) },
    Pair { colr: Colr::Own, ..pair("Foil", "Foldit", "Chakra Petch", 1.04, ["Tech", "Tech"]) },
    pair("Groove", "Fraunces", "Fraunces", 1.04, ["Fat", "Serif"]),
    pair("Epic", "Cinzel", "Cormorant Garamond", 1.04, ["Didone", "Serif"]),
    Pair { glow: true, ws: 0.12, ..pair("Disco", "Monoton", "Pacifico", 1.06, ["Wide", "Script"]) },
    pair("Deco", "Limelight", "Poiret One", 1.06, ["Didone", "Soft"]),
    pair("Haunt", "Nosifer", "IM Fell English", 1.16, ["Antique", "Serif"]),
    pair("Rodeo", "Sancreek", "Yellowtail", 1.06, ["Didone", "Script"]),
    Pair { script: true, ..pair("Waltz", "Corinthia", "Cormorant Garamond", 1.16, ["Script", "Serif"]) },
    pair("Brush", "Kaushan Script", "Kaushan Script", 1.1, ["Script", "Script"]),
    pair("Bounce", "Shantell Sans", "Shantell Sans", 1.1, ["Hand", "Hand"]),
    pair("Varsity", "Anybody", "Anybody", 1.02, ["Tall", "Tall"]),
    Pair { glow: true, ..pair("Marquee", "Doto", "Space Mono", 1.1, ["Pixel", "Tech"]) },
    pair("Gummy", "Sour Gummy", "Sour Gummy", 1.06, ["Round", "Soft"]),
    pair("Boom", "Bangers", "Permanent Marker", 1.04, ["Tall", "Hand"]),
    pair("Letter", "Special Elite", "Xanh Mono", 1.1, ["Serif", "Serif"]),
    Pair { glow: true, ..pair("Laser", "Tilt Prism", "Space Mono", 1.08, ["Soft", "Tech"]) },
];

/// The themes' own pairs (themes.rs: the page's skin fonts), in use over the one picked while a theme is on.
pub const THEMED: &[Pair] = &[
    pair("Stickman", "Permanent Marker", "Permanent Marker", 1.12, ["Hand", "Hand"]),
    pair("Spider", "Sedgwick Ave Display", "Permanent Marker", 1.1, ["Hand", "Hand"]),
    pair("Blocks", "Press Start 2P", "VT323", 1.35, ["Pixel", "Pixel"]),
    pair("Tactical", "Anton", "Chakra Petch", 1.02, ["Tall", "Tech"]),
    pair("Ops", "Black Ops One", "Chakra Petch", 1.06, ["Tall", "Tech"]),
    pair("Redline", "Unbounded", "Chakra Petch", 1.08, ["Wide", "Tech"]),
];

// (a mood with no face of its own for a script takes the next one's, till Tall or Serif, which have every script)
const NEXT: &[(&str, &str)] = &[("Fat", "Round"), ("Soft", "Round"), ("Hand", "Round"), ("Script", "Hand"), ("Round", "Tall"), ("Pixel", "Tech"), ("Tech", "Wide"), ("Wide", "Tall"), ("Antique", "Serif"), ("Didone", "Serif")];

// Each family's files, upright then italic, its Latin first (generated from the page's fonts/fonts.css and pairs.css)
const FAMS: &[(&str, &[&str], &[&str])] = &[
    ("Anton", &["Anton-400-latin.woff2", "Anton-400-latin-ext.woff2", "Anton-400-vietnamese.woff2"], &[]),
    ("Instrument Serif", &["InstrumentSerif-400-latin.woff2", "InstrumentSerif-400-latin-ext.woff2"], &["InstrumentSerif-400i-latin.woff2", "InstrumentSerif-400i-latin-ext.woff2"]),
    ("Yellowtail", &["Yellowtail-400-latin.woff2", "Yellowtail-400-latin-ext.woff2"], &[]),
    ("VT323", &["VT323-400-latin.woff2", "VT323-400-latin-ext.woff2"], &[]),
    ("Rubik Vinyl", &["RubikVinyl-400-latin.woff2", "RubikVinyl-400-latin-ext.woff2"], &[]),
    ("DM Serif Display", &["DMSerifDisplay-400-latin.woff2", "DMSerifDisplay-400-latin-ext.woff2"], &["DMSerifDisplay-400i-latin.woff2", "DMSerifDisplay-400i-latin-ext.woff2"]),
    ("Rubik Glitch", &["RubikGlitch-400-latin.woff2", "RubikGlitch-400-latin-ext.woff2"], &[]),
    ("Space Mono", &["SpaceMono-400-latin.woff2", "SpaceMono-400-latin-ext.woff2"], &["SpaceMono-400i-latin.woff2", "SpaceMono-400i-latin-ext.woff2"]),
    ("Sedgwick Ave Display", &["SedgwickAveDisplay-400-latin.woff2", "SedgwickAveDisplay-400-latin-ext.woff2"], &[]),
    ("Permanent Marker", &["PermanentMarker-400-latin.woff2"], &[]),
    ("Chakra Petch", &["ChakraPetch-500-latin.woff2", "ChakraPetch-500-latin-ext.woff2"], &["ChakraPetch-500i-latin.woff2", "ChakraPetch-500i-latin-ext.woff2"]),
    ("Unbounded", &["Unbounded-900-latin.woff2", "Unbounded-900-latin-ext.woff2"], &[]),
    ("Cormorant Garamond", &["CormorantGaramond-500-latin.woff2", "CormorantGaramond-500-latin-ext.woff2"], &["CormorantGaramond-500i-latin.woff2", "CormorantGaramond-500i-latin-ext.woff2"]),
    ("Black Ops One", &["BlackOpsOne-400-latin.woff2", "BlackOpsOne-400-latin-ext.woff2"], &[]),
    ("Special Elite", &["SpecialElite-400-latin.woff2", "SpecialElite-400-latin-ext.woff2"], &[]),
    ("Bagel Fat One", &["BagelFatOne-400-latin.woff2", "BagelFatOne-400-latin-ext.woff2"], &[]),
    ("Pacifico", &["Pacifico-400-latin.woff2", "Pacifico-400-latin-ext.woff2"], &[]),
    ("Climate Crisis", &["ClimateCrisis-400-latin.woff2", "ClimateCrisis-400-latin-ext.woff2"], &[]),
    ("Libre Bodoni", &["LibreBodoni-400-latin.woff2", "LibreBodoni-400-latin-ext.woff2"], &["LibreBodoni-400i-latin.woff2", "LibreBodoni-400i-latin-ext.woff2"]),
    ("IM Fell English", &["IMFellEnglish-400-latin.woff2"], &["IMFellEnglish-400i-latin.woff2"]),
    ("Tilt Neon", &["TiltNeon-400-latin.woff2", "TiltNeon-400-latin-ext.woff2"], &[]),
    ("Nabla", &["Nabla-400-latin.woff2", "Nabla-400-latin-ext.woff2"], &[]),
    ("Bungee Spice", &["BungeeSpice-400-latin.woff2", "BungeeSpice-400-latin-ext.woff2"], &[]),
    ("Shrikhand", &["Shrikhand-400-latin.woff2", "Shrikhand-400-latin-ext.woff2"], &[]),
    ("Kalnia Glaze", &["KalniaGlaze-700-latin.woff2", "KalniaGlaze-700-latin-ext.woff2"], &[]),
    ("Foldit", &["Foldit-900-latin.woff2", "Foldit-900-latin-ext.woff2"], &[]),
    ("Fraunces", &["Fraunces-900-latin.woff2", "Fraunces-900-latin-ext.woff2"], &["Fraunces-400i-latin.woff2", "Fraunces-400i-latin-ext.woff2"]),
    ("Cinzel", &["Cinzel-900-latin.woff2", "Cinzel-900-latin-ext.woff2"], &[]),
    ("Sancreek", &["Sancreek-400-latin.woff2", "Sancreek-400-latin-ext.woff2"], &[]),
    ("Corinthia", &["Corinthia-700-latin.woff2", "Corinthia-700-latin-ext.woff2"], &[]),
    ("Shantell Sans", &["ShantellSans-700-latin.woff2", "ShantellSans-700-latin-ext.woff2"], &["ShantellSans-500i-latin.woff2", "ShantellSans-500i-latin-ext.woff2"]),
    ("Anybody", &["Anybody-900-w75-latin.woff2", "Anybody-900-w75-latin-ext.woff2"], &["Anybody-800i-w75-latin.woff2", "Anybody-800i-w75-latin-ext.woff2"]),
    ("Doto", &["Doto-900-latin.woff2", "Doto-900-latin-ext.woff2"], &[]),
    ("Sour Gummy", &["SourGummy-900-w125-latin.woff2", "SourGummy-900-w125-latin-ext.woff2"], &["SourGummy-600i-w125-latin.woff2", "SourGummy-600i-w125-latin-ext.woff2"]),
    ("Bangers", &["Bangers-400-latin.woff2", "Bangers-400-latin-ext.woff2"], &[]),
    ("Xanh Mono", &[], &["XanhMono-400i-latin.woff2", "XanhMono-400i-latin-ext.woff2"]),
    ("Tilt Prism", &["TiltPrism-400-latin.woff2", "TiltPrism-400-latin-ext.woff2"], &[]),
    ("Monoton", &["Monoton-Regular.ttf"], &[]),
    ("Limelight", &["Limelight-Regular.ttf"], &[]),
    ("Nosifer", &["Nosifer-Regular.ttf"], &[]),
    ("Kaushan Script", &["KaushanScript-Regular.ttf"], &[]),
    ("Poiret One", &["PoiretOne-400-latin.woff2", "PoiretOne-400-latin-ext.woff2"], &[]),
    ("Abril Fatface", &["AbrilFatface-Regular.ttf"], &[]),
    ("Pirata One", &["PirataOne-Regular.ttf"], &[]),
    ("Press Start 2P", &["PressStart2P-Regular.ttf"], &[]),
    ("Orbitron", &["Orbitron-wght.ttf"], &[]),
    ("Playfair Display", &["PlayfairDisplay-wght.ttf"], &["PlayfairDisplay-Italic-wght.ttf"]),
];

// Each mood's face per script: upright, and italic where it has its own ("": the same file); from fonts/scripts.css
const MOODS: &[(&str, &[(Sc, &str, &str)])] = &[
    ("Tall", &[(Sc::Arab, "Lalezar-400-arabic.woff2", ""), (Sc::Telu, "NotoSansTelugu-900-w62.5-telugu.woff2", ""), (Sc::Knda, "AnekKannada-800-w75-kannada.woff2", ""), (Sc::Mlym, "AnekMalayalam-800-w75-malayalam.woff2", ""), (Sc::Taml, "AnekTamil-800-w75-tamil.woff2", ""), (Sc::Gujr, "AnekGujarati-800-w75-gujarati.woff2", ""), (Sc::Guru, "AnekGurmukhi-800-w75-gurmukhi.woff2", ""), (Sc::Beng, "AnekBangla-800-w75-bengali.woff2", ""), (Sc::Deva, "AnekDevanagari-800-w75-devanagari.woff2", "")]),
    ("Wide", &[(Sc::Arab, "NotoKufiArabic-900-arabic.woff2", ""), (Sc::Telu, "AnekTelugu-800-w125-telugu.woff2", ""), (Sc::Knda, "AnekKannada-800-w125-kannada.woff2", ""), (Sc::Mlym, "AnekMalayalam-800-w125-malayalam.woff2", ""), (Sc::Taml, "AnekTamil-800-w125-tamil.woff2", ""), (Sc::Gujr, "AnekGujarati-800-w125-gujarati.woff2", ""), (Sc::Guru, "AnekGurmukhi-800-w125-gurmukhi.woff2", ""), (Sc::Beng, "AnekBangla-800-w125-bengali.woff2", ""), (Sc::Deva, "AnekDevanagari-800-w125-devanagari.woff2", "")]),
    ("Didone", &[(Sc::Arab, "Rakkas-400-arabic.woff2", ""), (Sc::Telu, "NotoSerifTelugu-900-telugu.woff2", ""), (Sc::Knda, "NotoSerifKannada-900-kannada.woff2", ""), (Sc::Mlym, "NotoSerifMalayalam-900-malayalam.woff2", ""), (Sc::Taml, "NotoSerifTamil-900-w62.5-tamil.woff2", ""), (Sc::Gujr, "NotoSerifGujarati-900-gujarati.woff2", ""), (Sc::Guru, "NotoSerifGurmukhi-900-gurmukhi.woff2", ""), (Sc::Beng, "NotoSerifBengali-900-w62.5-bengali.woff2", ""), (Sc::Deva, "RozhaOne-400-devanagari.woff2", "")]),
    ("Round", &[(Sc::Arab, "BalooBhaijaan2-800-arabic.woff2", ""), (Sc::Telu, "BalooTammudu2-800-telugu.woff2", ""), (Sc::Knda, "BalooTamma2-800-kannada.woff2", ""), (Sc::Mlym, "BalooChettan2-800-malayalam.woff2", ""), (Sc::Taml, "BalooThambi2-800-tamil.woff2", ""), (Sc::Gujr, "BalooBhai2-800-gujarati.woff2", ""), (Sc::Guru, "BalooPaaji2-800-gurmukhi.woff2", ""), (Sc::Beng, "BalooDa2-800-bengali.woff2", ""), (Sc::Deva, "Baloo2-800-devanagari.woff2", "")]),
    ("Fat", &[(Sc::Arab, "Oi-400-arabic.woff2", ""), (Sc::Taml, "Coiny-400-tamil.woff2", ""), (Sc::Gujr, "Shrikhand-400-gujarati.woff2", ""), (Sc::Deva, "Modak-400-devanagari.woff2", "")]),
    ("Soft", &[(Sc::Arab, "Marhey-600-arabic.woff2", ""), (Sc::Telu, "BalooTammudu2-500-telugu.woff2", ""), (Sc::Knda, "BalooTamma2-500-kannada.woff2", ""), (Sc::Mlym, "Manjari-700-malayalam.woff2", ""), (Sc::Taml, "BalooThambi2-500-tamil.woff2", ""), (Sc::Guru, "BalooPaaji2-500-gurmukhi.woff2", ""), (Sc::Beng, "BalooDa2-500-bengali.woff2", ""), (Sc::Deva, "Akshar-500-devanagari.woff2", "")]),
    ("Script", &[(Sc::Arab, "ArefRuqaa-700-arabic.woff2", ""), (Sc::Telu, "LakkiReddy-400-telugu.woff2", ""), (Sc::Knda, "AkayaKanadaka-400-kannada.woff2", ""), (Sc::Mlym, "Chilanka-400-malayalam.woff2", ""), (Sc::Taml, "Kavivanar-400-tamil.woff2", ""), (Sc::Gujr, "Mogra-400-gujarati.woff2", ""), (Sc::Guru, "Langar-400-gurmukhi.woff2", ""), (Sc::Beng, "Galada-400-bengali.woff2", ""), (Sc::Deva, "Tillana-600-devanagari.woff2", "")]),
    ("Hand", &[(Sc::Arab, "ArefRuqaa-700-arabic.woff2", ""), (Sc::Telu, "AkayaTelivigala-400-telugu.woff2", ""), (Sc::Knda, "AkayaKanadaka-400-kannada.woff2", ""), (Sc::Mlym, "Chilanka-400-malayalam.woff2", ""), (Sc::Taml, "Kavivanar-400-tamil.woff2", ""), (Sc::Gujr, "Farsan-400-gujarati.woff2", ""), (Sc::Guru, "Langar-400-gurmukhi.woff2", ""), (Sc::Beng, "Alkatra-700-bengali.woff2", ""), (Sc::Deva, "Kalam-700-devanagari.woff2", "")]),
    ("Tech", &[(Sc::Arab, "ReemKufi-700-arabic.woff2", ""), (Sc::Mlym, "Gayathri-700-malayalam.woff2", ""), (Sc::Gujr, "KumarOne-400-gujarati.woff2", ""), (Sc::Beng, "Mina-700-bengali.woff2", ""), (Sc::Deva, "Sarpanch-800-devanagari.woff2", "")]),
    ("Pixel", &[(Sc::Arab, "Handjet-500-arabic.woff2", "")]),
    ("Antique", &[(Sc::Arab, "Blaka-400-arabic.woff2", ""), (Sc::Mlym, "Arima-700-malayalam.woff2", ""), (Sc::Taml, "Arima-700-tamil.woff2", ""), (Sc::Deva, "Jaini-400-devanagari.woff2", "")]),
    ("Serif", &[(Sc::Arab, "Amiri-400-arabic.woff2", ""), (Sc::Telu, "TiroTelugu-400-telugu.woff2", "TiroTelugu-400i-telugu.woff2"), (Sc::Knda, "TiroKannada-400-kannada.woff2", "TiroKannada-400i-kannada.woff2"), (Sc::Mlym, "NotoSerifMalayalam-500-malayalam.woff2", ""), (Sc::Taml, "TiroTamil-400-tamil.woff2", "TiroTamil-400i-tamil.woff2"), (Sc::Gujr, "Rasa-500-gujarati.woff2", ""), (Sc::Guru, "TiroGurmukhi-400-gurmukhi.woff2", "TiroGurmukhi-400i-gurmukhi.woff2"), (Sc::Beng, "TiroBangla-400-bengali.woff2", "TiroBangla-400i-bengali.woff2"), (Sc::Deva, "TiroDevanagariHindi-400-devanagari.woff2", "TiroDevanagariHindi-400i-devanagari.woff2")]),
    ("Nastaliq", &[(Sc::Urdu, "NotoNastaliqUrdu-400-arabic.woff2", "")]),
];

files!(
    "Anton-400-latin.woff2", "Anton-400-latin-ext.woff2", "Anton-400-vietnamese.woff2", "InstrumentSerif-400-latin.woff2",
    "InstrumentSerif-400-latin-ext.woff2", "InstrumentSerif-400i-latin.woff2", "InstrumentSerif-400i-latin-ext.woff2", "Yellowtail-400-latin.woff2",
    "Yellowtail-400-latin-ext.woff2", "VT323-400-latin.woff2", "VT323-400-latin-ext.woff2", "RubikVinyl-400-latin.woff2",
    "RubikVinyl-400-latin-ext.woff2", "DMSerifDisplay-400-latin.woff2", "DMSerifDisplay-400-latin-ext.woff2", "DMSerifDisplay-400i-latin.woff2",
    "DMSerifDisplay-400i-latin-ext.woff2", "RubikGlitch-400-latin.woff2", "RubikGlitch-400-latin-ext.woff2", "SpaceMono-400-latin.woff2",
    "SpaceMono-400-latin-ext.woff2", "SpaceMono-400i-latin.woff2", "SpaceMono-400i-latin-ext.woff2", "SedgwickAveDisplay-400-latin.woff2",
    "SedgwickAveDisplay-400-latin-ext.woff2", "PermanentMarker-400-latin.woff2", "ChakraPetch-500-latin.woff2", "ChakraPetch-500-latin-ext.woff2",
    "ChakraPetch-500i-latin.woff2", "ChakraPetch-500i-latin-ext.woff2", "Unbounded-900-latin.woff2", "Unbounded-900-latin-ext.woff2",
    "CormorantGaramond-500-latin.woff2", "CormorantGaramond-500-latin-ext.woff2", "CormorantGaramond-500i-latin.woff2", "CormorantGaramond-500i-latin-ext.woff2",
    "BlackOpsOne-400-latin.woff2", "BlackOpsOne-400-latin-ext.woff2", "SpecialElite-400-latin.woff2", "SpecialElite-400-latin-ext.woff2",
    "BagelFatOne-400-latin.woff2", "BagelFatOne-400-latin-ext.woff2", "Pacifico-400-latin.woff2", "Pacifico-400-latin-ext.woff2",
    "ClimateCrisis-400-latin.woff2", "ClimateCrisis-400-latin-ext.woff2", "LibreBodoni-400-latin.woff2", "LibreBodoni-400-latin-ext.woff2",
    "LibreBodoni-400i-latin.woff2", "LibreBodoni-400i-latin-ext.woff2", "IMFellEnglish-400-latin.woff2", "IMFellEnglish-400i-latin.woff2",
    "TiltNeon-400-latin.woff2", "TiltNeon-400-latin-ext.woff2", "Nabla-400-latin.woff2", "Nabla-400-latin-ext.woff2",
    "BungeeSpice-400-latin.woff2", "BungeeSpice-400-latin-ext.woff2", "Shrikhand-400-latin.woff2", "Shrikhand-400-latin-ext.woff2",
    "KalniaGlaze-700-latin.woff2", "KalniaGlaze-700-latin-ext.woff2", "Foldit-900-latin.woff2", "Foldit-900-latin-ext.woff2",
    "Fraunces-900-latin.woff2", "Fraunces-900-latin-ext.woff2", "Fraunces-400i-latin.woff2", "Fraunces-400i-latin-ext.woff2",
    "Cinzel-900-latin.woff2", "Cinzel-900-latin-ext.woff2", "Sancreek-400-latin.woff2", "Sancreek-400-latin-ext.woff2",
    "Corinthia-700-latin.woff2", "Corinthia-700-latin-ext.woff2", "ShantellSans-700-latin.woff2", "ShantellSans-700-latin-ext.woff2",
    "ShantellSans-500i-latin.woff2", "ShantellSans-500i-latin-ext.woff2", "Anybody-900-w75-latin.woff2", "Anybody-900-w75-latin-ext.woff2",
    "Anybody-800i-w75-latin.woff2", "Anybody-800i-w75-latin-ext.woff2", "Doto-900-latin.woff2", "Doto-900-latin-ext.woff2",
    "SourGummy-900-w125-latin.woff2", "SourGummy-900-w125-latin-ext.woff2", "SourGummy-600i-w125-latin.woff2", "SourGummy-600i-w125-latin-ext.woff2",
    "Bangers-400-latin.woff2", "Bangers-400-latin-ext.woff2", "XanhMono-400i-latin.woff2", "XanhMono-400i-latin-ext.woff2",
    "TiltPrism-400-latin.woff2", "TiltPrism-400-latin-ext.woff2", "Monoton-Regular.ttf", "Limelight-Regular.ttf",
    "Nosifer-Regular.ttf", "KaushanScript-Regular.ttf", "PoiretOne-400-latin.woff2", "PoiretOne-400-latin-ext.woff2",
    "AbrilFatface-Regular.ttf", "PirataOne-Regular.ttf", "PressStart2P-Regular.ttf", "Orbitron-wght.ttf",
    "PlayfairDisplay-wght.ttf", "PlayfairDisplay-Italic-wght.ttf", "Lalezar-400-arabic.woff2", "NotoSansTelugu-900-w62.5-telugu.woff2",
    "AnekKannada-800-w75-kannada.woff2", "AnekMalayalam-800-w75-malayalam.woff2", "AnekTamil-800-w75-tamil.woff2", "AnekGujarati-800-w75-gujarati.woff2",
    "AnekGurmukhi-800-w75-gurmukhi.woff2", "AnekBangla-800-w75-bengali.woff2", "AnekDevanagari-800-w75-devanagari.woff2", "NotoKufiArabic-900-arabic.woff2",
    "AnekTelugu-800-w125-telugu.woff2", "AnekKannada-800-w125-kannada.woff2", "AnekMalayalam-800-w125-malayalam.woff2", "AnekTamil-800-w125-tamil.woff2",
    "AnekGujarati-800-w125-gujarati.woff2", "AnekGurmukhi-800-w125-gurmukhi.woff2", "AnekBangla-800-w125-bengali.woff2", "AnekDevanagari-800-w125-devanagari.woff2",
    "Rakkas-400-arabic.woff2", "NotoSerifTelugu-900-telugu.woff2", "NotoSerifKannada-900-kannada.woff2", "NotoSerifMalayalam-900-malayalam.woff2",
    "NotoSerifTamil-900-w62.5-tamil.woff2", "NotoSerifGujarati-900-gujarati.woff2", "NotoSerifGurmukhi-900-gurmukhi.woff2", "NotoSerifBengali-900-w62.5-bengali.woff2",
    "RozhaOne-400-devanagari.woff2", "BalooBhaijaan2-800-arabic.woff2", "BalooTammudu2-800-telugu.woff2", "BalooTamma2-800-kannada.woff2",
    "BalooChettan2-800-malayalam.woff2", "BalooThambi2-800-tamil.woff2", "BalooBhai2-800-gujarati.woff2", "BalooPaaji2-800-gurmukhi.woff2",
    "BalooDa2-800-bengali.woff2", "Baloo2-800-devanagari.woff2", "Oi-400-arabic.woff2", "Coiny-400-tamil.woff2",
    "Shrikhand-400-gujarati.woff2", "Modak-400-devanagari.woff2", "Marhey-600-arabic.woff2", "BalooTammudu2-500-telugu.woff2",
    "BalooTamma2-500-kannada.woff2", "Manjari-700-malayalam.woff2", "BalooThambi2-500-tamil.woff2", "BalooPaaji2-500-gurmukhi.woff2",
    "BalooDa2-500-bengali.woff2", "Akshar-500-devanagari.woff2", "ArefRuqaa-700-arabic.woff2", "LakkiReddy-400-telugu.woff2",
    "AkayaKanadaka-400-kannada.woff2", "Chilanka-400-malayalam.woff2", "Kavivanar-400-tamil.woff2", "Mogra-400-gujarati.woff2",
    "Langar-400-gurmukhi.woff2", "Galada-400-bengali.woff2", "Tillana-600-devanagari.woff2", "AkayaTelivigala-400-telugu.woff2",
    "Farsan-400-gujarati.woff2", "Alkatra-700-bengali.woff2", "Kalam-700-devanagari.woff2", "ReemKufi-700-arabic.woff2",
    "Gayathri-700-malayalam.woff2", "KumarOne-400-gujarati.woff2", "Mina-700-bengali.woff2", "Sarpanch-800-devanagari.woff2",
    "Handjet-500-arabic.woff2", "Blaka-400-arabic.woff2", "Arima-700-malayalam.woff2", "Arima-700-tamil.woff2",
    "Jaini-400-devanagari.woff2", "Amiri-400-arabic.woff2", "TiroTelugu-400-telugu.woff2", "TiroTelugu-400i-telugu.woff2",
    "TiroKannada-400-kannada.woff2", "TiroKannada-400i-kannada.woff2", "NotoSerifMalayalam-500-malayalam.woff2", "TiroTamil-400-tamil.woff2",
    "TiroTamil-400i-tamil.woff2", "Rasa-500-gujarati.woff2", "TiroGurmukhi-400-gurmukhi.woff2", "TiroGurmukhi-400i-gurmukhi.woff2",
    "TiroBangla-400-bengali.woff2", "TiroBangla-400i-bengali.woff2", "TiroDevanagariHindi-400-devanagari.woff2", "TiroDevanagariHindi-400i-devanagari.woff2",
    "NotoNastaliqUrdu-400-arabic.woff2",
    // (the screens' own mono face: FACES)
    "MartianMono-latin.woff2", "MartianMono-latin-ext.woff2", "MartianMono-cyrillic.woff2", "MartianMono-cyrillic-ext.woff2",
    // (home's cards' face: FACES)
    "Inter-500-latin.woff2", "Inter-500-latin-ext.woff2", "Inter-700-latin.woff2", "Inter-700-latin-ext.woff2",
);

// a family's files in a style (italic or upright), else in its other one — the page makes up no italics
// (font-synthesis: none): a face with none is drawn upright, as Xanh Mono, italic only, always is italic
fn style(family: &str, italic: bool) -> &'static [&'static str] {
    FAMS.iter().find(|f| f.0 == family).map_or(&[], |f| if italic && !f.2.is_empty() || f.1.is_empty() { f.2 } else { f.1 })
}

// a script's face in a mood (italic: its italic one where it has its own), else in the next mood's
fn mood_face(mood: &str, sc: Sc, italic: bool) -> Option<&'static str> {
    let mut m = Some(mood);
    while let Some(name) = m {
        if let Some(f) = MOODS.iter().find(|x| x.0 == name).and_then(|x| x.1.iter().find(|y| y.0 == sc)) {
            return Some(if italic && !f.2.is_empty() { f.2 } else { f.1 });
        }
        m = NEXT.iter().find(|x| x.0 == name).map(|x| x.1);
    }
    None
}

// a lyric family's own files, in order: the pair's face; Urdu's Nastaliq, before any other face with Arabic's letters
// (unicode can't tell Urdu's from Arabic's) — after the pair's, so a space is still the pair's, and right-to-left
// words stay apart (ui.rs turns them round); then a face for each script in the words, from that face's mood
pub(crate) fn chain(k: usize, role: u8, mask: u16) -> Vec<&'static str> {
    let (pr, italic) = (pair_at(k), role == 2); // (past the pairs: the themes'; past them the user's own)
    let mut out: Vec<&'static str> = if k >= OWN_K { vec![pr.name] } else { style(if role == 0 { pr.big } else { pr.second }, italic).to_vec() };
    if k >= OWN_K {
        out.extend(style(if role == 0 { PAIRS[0].big } else { PAIRS[0].second }, false)); // (letters theirs lacks — Latin in a Hindi-only font —: Poster's)
    }
    if mask & 1 << Sc::Urdu as u16 != 0 {
        out.extend(mood_face("Nastaliq", Sc::Urdu, false));
    }
    for sc in ALL {
        if mask & 1 << sc as u16 != 0 {
            if let Some(f) = mood_face(pr.sc[(role > 0) as usize], sc, italic).filter(|f| !out.contains(f)) {
                out.push(f);
            }
        }
    }
    out
}

static NOW: AtomicUsize = AtomicUsize::new(0); // (the pair in use)
static SEEN: AtomicU16 = AtomicU16::new(0); // (the scripts the lyrics have been drawn in)
static SHOWN: AtomicU32 = AtomicU32::new(0); // (the pairs drawn: a bit each)
static MOOD: AtomicU64 = AtomicU64::new(0); // (the mood's highlight and second colour: a colour face's palette)
static TINTED: AtomicU32 = AtomicU32::new(0); // (colour faces given a mood's colours)
static TURNED: AtomicU32 = AtomicU32::new(0); // (the most rows a wrapped right-to-left line was turned on, since the log)
static COMING: AtomicU8 = AtomicU8::new(0); // (the last word drawn: its part still to be sung, in % of its lit colour)
static OPENED: Mutex<Vec<(&'static str, FontData)>> = Mutex::new(Vec::new());
static BASE: Mutex<Vec<(String, FontData)>> = Mutex::new(Vec::new()); // (the faces after every family's own: install, emoji_use)
static THEME: AtomicUsize = AtomicUsize::new(usize::MAX); // (a theme's pair over the one picked: its place in THEMED)
static PAPER: AtomicBool = AtomicBool::new(false); // (a theme of dark ink on a light page: Stickman's)

/// A theme on (its name) or none: its pair in use over the one picked, from the next frame on (themes.rs).
pub fn theme(name: Option<&str>) {
    THEME.store(name.and_then(|n| THEMED.iter().position(|p| p.name == n)).unwrap_or(usize::MAX), Relaxed);
    let luma = |c: u32| (c >> 16 & 255) * 299 + (c >> 8 & 255) * 587 + (c & 255) * 114;
    PAPER.store(name.and_then(|n| crate::themes::SKINS.iter().find(|s| s.name == n)).is_some_and(|s| luma(s.ink) < luma(s.bg)), Relaxed);
}

// (the letters' weight for the page they're on: install)
fn weight(ctx: &egui::Context) {
    let f = crate::dwrite::transfer(PAPER.load(Relaxed)); // (Chromium's weight: dwrite.rs)
    if ctx.global_style().visuals.text_options.color_transfer_function != f {
        ctx.all_styles_mut(|s| s.visuals.text_options.color_transfer_function = f);
    }
}

// (the pair in use: a theme's — counted after the 32 — or the one picked)
fn k_now() -> usize {
    match THEME.load(Relaxed) {
        t if t < THEMED.len() => PAIRS.len() + t,
        _ => NOW.load(Relaxed),
    }
}

fn pair_at(k: usize) -> &'static Pair {
    PAIRS.get(k).or_else(|| THEMED.get(k.checked_sub(PAIRS.len())?)).or_else(|| owns().get(k.checked_sub(OWN_K)?).copied()).unwrap_or(&PAIRS[0])
}

/// Whether a family is built in (themes.rs: its faces).
#[cfg(test)]
pub fn has_family(name: &str) -> bool {
    !style(name, false).is_empty()
}

// (Linux has none of Windows' faces: a stack's last face there is the app's own nearest it — Impact's the poster face,
// Anton; Georgia's Playfair Display, upright and italic)
#[cfg(not(windows))]
const STAND_IN: &[(&str, &str)] = &[
    ("impact.ttf", "Anton-400-latin.woff2"),
    ("georgia.ttf", "PlayfairDisplay-wght.ttf"),
    ("georgiai.ttf", "PlayfairDisplay-Italic-wght.ttf"),
    // (Segoe UI's heavy cut, the words' own face — GoFlow's word, Extreme's UI words —: the app's own bold sans)
    ("SegUIVar.ttf", "Inter-700-latin.woff2"),
    ("segoeuib.ttf", "Inter-700-latin-ext.woff2"),
];

// A face file opened, once — a WOFF2 one unpacked —, by its name: one built in, or one of Windows' own
fn open(name: &'static str) -> Option<FontData> {
    #[cfg(not(windows))]
    let name = STAND_IN.iter().find(|s| s.0 == name).map_or(name, |s| s.1);
    let mut done = OPENED.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(d) = done.iter().find(|x| x.0 == name) {
        return Some(d.1.clone());
    }
    let data = match file(name) {
        Some(b) if name.ends_with(".woff2") => FontData::from_owned(woff2(b).map_err(|e| eprintln!("font {name}: {e}")).ok()?),
        Some(b) => FontData::from_static(b),
        None => FontData::from_static(mapped(&win_fonts().join(name))?),
    };
    // (Orbitron's one file has every weight: the page's is its 900)
    let data = if name == "Orbitron-wght.ttf" { data.tweak(FontTweak { coords: VariationCoords::new([(b"wght", 900.)]), ..Default::default() }) } else { data };
    done.push((name, data.clone()));
    Some(data)
}

/// The pair kept (Settings › Lyrics font; the store's netherflow.font, '' for Poster) or picked, by its name: in use
/// from the next frame on. Nothing is opened till it's drawn.
/// The user's own font ("own:<file>", in the profile's fonts folder) too: Poster if it's gone or broken.
pub fn pick(name: &str) {
    let k = if name.starts_with("own:") { own_k(name).map_err(|e| eprintln!("font {name}: {e}")).unwrap_or(0) } else { PAIRS.iter().position(|p| p.name == name).unwrap_or(0) };
    NOW.store(k, Relaxed);
}

/// A face file opened (built in, or Windows' own), for words drawn outside egui (Extreme lyrics: extreme/raster.rs).
pub fn opened(name: &'static str) -> Option<FontData> {
    open(name)
}

/// … one already open, by the name egui has it under: a lyrics face, given by Lyrics below (letters.rs).
pub fn known(name: &str) -> Option<FontData> {
    OPENED.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|x| x.0 == name).map(|x| x.1.clone())
}

/// A built-in family's Latin letters as a file, for the phone's Kotlin screens: made once, in the app's cache folder.
pub fn face_file(family: &str, italic: bool) -> String {
    static MADE: Mutex<Vec<(&str, String)>> = Mutex::new(Vec::new());
    let Some(&f) = style(family, italic).first() else { return String::new() };
    let mut made = MADE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(x) = made.iter().find(|x| x.0 == f) {
        return x.1.clone();
    }
    let to = std::env::temp_dir().join(format!("{f}.ttf"));
    let path = open(f).and_then(|d| std::fs::write(&to, d.bytes()).ok()).map_or(String::new(), |_| to.to_string_lossy().into_owned());
    made.push((f, path.clone()));
    path
}

/// The pair in use's faces (role: as family's) with those of every script in `t`, opened: what family() gives egui, for
/// words drawn outside it (Extreme lyrics).
pub fn faces(role: u8, t: &str) -> Vec<FontData> {
    chain(in_use(), role, scripts(t)).into_iter().filter_map(open).collect()
}

fn has(f: &FontData, c: char) -> bool {
    use skrifa::MetadataProvider;
    skrifa::FontRef::from_index(f.font.as_ref().as_ref(), f.index).is_ok_and(|f| f.charmap().map(c).is_some_and(|g| g.to_u32() != 0))
}

// (heavy faces for a poster word's letters ours lack: Windows' own — Cyrillic and Greek, Japanese, Korean, Chinese, the
// rest —, and where there are none the app's own Cyrillic)
const HEAVY: [&str; 8] = ["impact.ttf", "YuGothB.ttc", "malgunbd.ttf", "msyhbd.ttc", "seguibl.ttf", "segoeuib.ttf", "MartianMono-cyrillic.woff2", "MartianMono-cyrillic-ext.woff2"];
static CTX: OnceLock<egui::Context> = OnceLock::new(); // (egui, that finds the system's faces for any other: install)

/// What a poster word is drawn in (spread.rs), as files: the poster face (`theme`: the theme's own), then the lyric font's
/// for the words' scripts; letters none of them has in the heavy face with the most of them, else in the system's.
pub fn poster(theme: Option<&str>, t: &str) -> Vec<FontData> {
    let own = theme.map_or(FACES.iter().find(|f| f.0 == "poster").map_or(&[][..], |f| f.1), |f| style(f, false));
    let mut out: Vec<FontData> = own.iter().copied().chain(chain(in_use(), 0, scripts(t))).filter_map(open).collect();
    let mut left: Vec<char> = t.chars().filter(|c| c.is_alphabetic() && !out.iter().any(|f| has(f, *c))).collect();
    let heavy = |n: &&'static str| Some(open(n)?.tweak(FontTweak { coords: VariationCoords::new(n.starts_with("Martian").then_some((b"wght", 800.))), ..Default::default() }));
    while let Some(&c) = left.first() {
        let heavy = HEAVY.iter().rev().filter_map(heavy).filter(|f| has(f, c)).max_by_key(|f| left.iter().filter(|c| has(f, **c)).count());
        let f = heavy.or_else(|| {
            CTX.get()?.fonts_mut(|f| {
                f.has_glyph(&FontId::proportional(14.), c);
                f.discovered_fonts().iter().map(|i| i.data.clone()).find(|d| has(d, c))
            })
        });
        left.retain(|x| *x != c && !f.as_ref().is_some_and(|f| has(f, *x)));
        out.extend(f);
    }
    out
}

/// A pair by its name — one of the pairs, or past them a theme's own — else the one in use (a story's lyrics: story.rs).
pub fn pair_k(name: &str) -> usize {
    if name.starts_with("own:") {
        return own_k(name).unwrap_or(0); // (the user's own: Poster where its file isn't)
    }
    PAIRS.iter().chain(THEMED).position(|p| p.name == name).unwrap_or_else(k_now)
}

/// Pair k itself (past the pairs: a theme's).
pub fn pair_of(k: usize) -> &'static Pair {
    pair_at(k)
}

/// Pair k's family for the words `t` (its face for the role, as family's — a colour face in the mood's, too), its files opened
/// first — away from egui's lock, so the screen's drawing isn't held up while they're read (a story's lyrics, drawn in
/// a pair that may not be the one in use: story.rs).
pub fn family_k(k: usize, role: u8, t: &str) -> FontFamily {
    for f in chain(k, role, scripts(t)) {
        open(f);
    }
    FontFamily::Name(format!("lyr {k} {role} {}{}", scripts(t), tint(pair_at(k).colr, role, MOOD.load(Relaxed))).into())
}

/// Which pair is in use: one of the pairs, or past them a theme's own (k_now).
pub fn in_use() -> usize {
    k_now()
}

/// The pair in use (a theme's own while it's on, as the page's curPair).
pub fn now() -> &'static Pair {
    pair_at(k_now())
}

/// What lyrics are drawn in (ui.rs's Fam::Lyr): the pair in use's big face (0), its second upright (1) or in italic
/// (2), with the faces of every script in the words `t`. A colour face turned to the mood's colours: a family of its
/// own for each mood (tint).
pub fn family(role: u8, t: &str) -> FontFamily {
    let tint = tint(now().colr, role, MOOD.load(Relaxed));
    FontFamily::Name(format!("lyr {} {role} {}{tint}", in_use(), scripts(t)).into()) // (a theme's: past the pairs)
}

// A colour face's mood in its family's name: " <highlight><second>" in hex, a Hue face's highlight alone (all tints
// reads of it). egui keeps every face it's given for the whole run, a copy of the file each (0.1–0.3 MB), and the
// colours of covers and your own are endless: those snapped. The list's 60 moods keep theirs.
fn tint(colr: Colr, role: u8, m: u64) -> String {
    let (a, b) = ((m >> 24) as u32, m as u32 & 0xFFFFFF);
    let listed = crate::moods::MOODS.iter().any(|x| (x.a, x.b) == (a, b));
    let s = |c: u32| if listed { c } else { snap(c) };
    match colr {
        Colr::Ab if role == 0 => format!(" {:06x}{:06x}", s(a), s(b)),
        Colr::Hue(_) if role == 0 => format!(" {:06x}000000", s(a)),
        _ => String::new(),
    }
}

// (a colour as one of 34: its hue one of 16, fully saturated, 60 % or fully bright; a grey one of two)
// ponytail: a colour face's copies stop at 34, Hype's two colours' at 34² (about 290 from covers, whose highlight is
// fully bright): egui frees no face. Past that, a coarser snap, or a cap that falls back to the face's own colours
fn snap(c: u32) -> u32 {
    let [r, g, b] = [c >> 16, c >> 8, c].map(|v| (v & 255) as f32 / 255.);
    let (mx, mn) = (r.max(g).max(b), r.min(g).min(b));
    let sat = if mx > 0. { (mx - mn) / mx } else { 0. };
    let (s, v) = (if sat < 0.2 { 0. } else { 1. }, if mx < 0.8 { 0.6 } else { 1. });
    let d = (mx - mn).max(1e-6);
    let h = if mx == r { ((g - b) / d).rem_euclid(6.) } else if mx == g { (b - r) / d + 2. } else { (r - g) / d + 4. };
    let h = (h * 16. / 6.).round() % 16. * 6. / 16.; // (in sixths of the wheel, as HSV's: one of 16)
    let f = |n: f32| v - v * s * ((n + h) % 6.).min(4. - (n + h) % 6.).clamp(0., 1.);
    let ch = |x: f32| (x * 255.).round() as u32;
    ch(f(5.)) << 16 | ch(f(3.)) << 8 | ch(f(1.))
}

#[cfg(test)]
mod snapped {
    use super::{snap, tint, Colr};
    use std::collections::HashSet;
    // every colour there is comes to one of 34, and those stay as they are; 20,000 made-up covers' moods give Hype (two
    // colours) under 300 faces, Voxel and Glaze (the highlight's hue) 16 at most; the list's moods keep their colours
    #[test]
    fn a_colour_faces_copies_stop() {
        let all: HashSet<u32> = (0..1u32 << 24).map(snap).collect();
        assert_eq!(all.len(), 34);
        assert!(all.iter().all(|&c| snap(c) == c));
        assert_eq!([0xff0000, 0xffffff, 0x000000].map(snap), [0xff0000, 0xffffff, 0x999999]);
        let (mut x, mut ab, mut hue) = (0x9e3779b97f4a7c15u64, HashSet::new(), HashSet::new());
        for _ in 0..20_000 {
            let px: Vec<[u8; 3]> = (0..400).map(|_| {
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                [x as u8, (x >> 8) as u8, (x >> 16) as u8]
            }).collect();
            let Some(m) = crate::moods::from_cover(&px) else { continue };
            let m = (m.a as u64) << 24 | m.b as u64;
            ab.insert(tint(Colr::Ab, 0, m));
            hue.insert(tint(Colr::Hue(&[]), 0, m));
        }
        assert!(ab.len() < 300 && hue.len() <= 16, "{} faces for Hype, {} for Voxel", ab.len(), hue.len());
        for m in crate::moods::MOODS {
            assert_eq!(tint(Colr::Ab, 0, (m.a as u64) << 24 | m.b as u64), format!(" {:06x}{:06x}", m.a, m.b));
        }
        assert_eq!([tint(Colr::Hue(&[]), 0, 0xff0000_123456), tint(Colr::Ab, 1, 0xff0000_123456)], [" ff0000000000", ""]);
    }
}

/// The mood's colours (screen.rs, each frame: the mood's own, not the eased ones on screen): the colour faces' palette,
/// as the page's moodPalette writes it as each mood is put on.
pub fn mood(a: u32, b: u32) {
    MOOD.store((a as u64) << 24 | b as u64, Relaxed);
}

/// The room either side of a sung word that its lit edge sweeps across, in ems: the page's .14em — a script face's
/// .32em, room for its swashes (Waltz: .fp-script .cur .w > span).
pub fn pad() -> f32 {
    if now().script { 0.32 } else { 0.14 }
}

/// The pair in use is a colour face (Voxel, Hype, Glaze, Foil: the page's colrPair). A colour letter takes no colour,
/// only its alpha (epaint's colour glyphs, as the page's), so what's still to be sung is dimmed by its opacity instead.
pub fn colr() -> bool {
    now().colr != Colr::No
}

/// What's still to be sung of a word lit in `lit`: under a colour face, `lit` at `k` (the page's .fp-colr — the sweep's
/// mask at 30 %, whatever the look's own dim colour; a lettered look's opacity, its COLR_DIM); else the look's own `dim`.
/// Its share of the lit colour kept for the log.
pub fn to_come(lit: Color32, dim: Color32, k: f32) -> Color32 {
    let c = if colr() { crate::ui::fade(lit, k) } else { dim };
    COMING.store((c.a() as f32 * 100. / lit.a().max(1) as f32).round() as u8, Relaxed);
    c
}

/// A wrapped right-to-left line's rows (ui.rs turns each round), counted for the log.
pub fn turned(rows: Vec<String>) -> Vec<String> {
    TURNED.fetch_max(rows.len() as u32, Relaxed);
    rows
}

/// The sung line's height, in ems: the pair's (the page's --cur-lh), or more for a script that stands taller (--sc-lh:
/// the measured ink of a sung line and its stacked forms in the script's tallest faces).
pub fn cur_lh(t: &str) -> f32 {
    let lh = now().lh;
    match script(t) {
        None => lh,
        Some(Sc::Mlym | Sc::Beng | Sc::Guru) => lh.max(1.25),
        Some(Sc::Arab | Sc::Telu) => lh.max(1.45),
        Some(Sc::Knda) => lh.max(1.4),
        Some(Sc::Urdu) => lh.max(1.9),
        Some(_) => lh.max(1.3),
    }
}

// A colour face's palette in a mood (highlight `a`, second colour `b`), as the page's moodPalette turns it: the mood's
// two colours, or each of the face's own given the highlight's hue in OKLCH, its lightness and chroma kept (a grey stays
// grey; a grey highlight greys them all). None: the face keeps its own.
fn tints(colr: Colr, a: u32, b: u32) -> Option<Vec<u32>> {
    let [_, ca, ha] = lch(a);
    match colr {
        Colr::Ab => Some(vec![a, b]),
        Colr::Hue(own) => Some(own.iter().map(|&c| match lch(c) {
            [_, ch, _] if ch < 0.03 => c,
            [l, ch, _] => from_lch([l, if ca < 0.03 { 0. } else { ch }, ha]),
        }).collect()),
        Colr::No | Colr::Own => None,
    }
}

// (the page's toLch and fromLch: a colour in OKLCH — lightness, chroma, hue — and back, out-of-range parts cut)
fn lch(c: u32) -> [f64; 3] {
    let lin = |v: u32| {
        let v = (v & 255) as f64 / 255.;
        if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    };
    let (r, g, b) = (lin(c >> 16), lin(c >> 8), lin(c));
    let l = (0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b).cbrt();
    let m = (0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b).cbrt();
    let s = (0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b).cbrt();
    let (aa, bb) = (1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s, 0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s);
    [0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s, aa.hypot(bb), bb.atan2(aa)]
}

fn from_lch([l0, c, h]: [f64; 3]) -> u32 {
    let (a, b) = (c * h.cos(), c * h.sin());
    let (l, m, s) = ((l0 + 0.3963377774 * a + 0.2158037573 * b).powi(3), (l0 - 0.1055613458 * a - 0.0638541728 * b).powi(3), (l0 - 0.0894841775 * a - 1.291485548 * b).powi(3));
    let gam = |v: f64| (if v <= 0.0031308 { 12.92 * v } else { 1.055 * v.powf(1. / 2.4) - 0.055 }).clamp(0., 1.);
    let ch = |v: f64| (gam(v) * 255.).round() as u32;
    ch(4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s) << 16 | ch(-1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s) << 8 | ch(-0.0041960863 * l - 0.7034186147 * m + 1.707614701 * s)
}

// A colour face's file with its first palette's colours put in its place (the page's override-colors, each opaque): a
// copy, its CPAL table's colour records written over. None: no palette in it.
fn recolour(font: &[u8], cols: &[u32]) -> Option<Vec<u8>> {
    let u16_at = |o: usize| font.get(o..o + 2).map(|b| u16::from_be_bytes([b[0], b[1]]) as usize);
    let u32_at = |o: usize| font.get(o..o + 4).map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]) as usize);
    let at = (0..u16_at(4)?).map(|i| 12 + 16 * i).find(|&r| font.get(r..r + 4) == Some(b"CPAL"))?;
    let cpal = u32_at(at + 8)?;
    let (entries, records, first) = (u16_at(cpal + 2)?, u32_at(cpal + 8)?, u16_at(cpal + 12)?);
    let mut out = font.to_vec();
    for (i, c) in cols.iter().take(entries).enumerate() {
        let r = cpal + records + 4 * (first + i);
        out.get_mut(r..r + 4)?.copy_from_slice(&[*c as u8, (c >> 8) as u8, (c >> 16) as u8, 255]); // (blue, green, red, alpha)
    }
    Some(out)
}

// The lyrics' families, built as egui first meets each one ("lyr <pair> <face> <scripts>", and a colour face's mood):
// their files opened then
struct Lyrics;

impl FontProvider for Lyrics {
    fn fonts_for_family(&self, family: &FontFamily) -> Vec<FontInsert> {
        let FontFamily::Name(n) = family else { return Vec::new() };
        // (a theme's face for the screens' words, "face:<italic>:<family>" — themes.rs: its files, then the faces every text has)
        if let Some((i, fam)) = n.strip_prefix("face:").and_then(|r| r.split_once(':')) {
            let own = style(fam, i == "1").iter().filter_map(|f| Some(FontInsert { name: f.to_string(), data: open(f)?, families: Vec::new() }));
            return own.chain(BASE.lock().unwrap_or_else(|e| e.into_inner()).iter().map(|(name, data)| FontInsert { name: name.clone(), data: data.clone(), families: Vec::new() })).collect();
        }
        let v: Vec<&str> = n.split(' ').collect();
        let [kind @ ("lyr" | "chip"), k, role, mask, ref tint @ ..] = v[..] else { return Vec::new() };
        let (Ok(k), Ok(role), Ok(mask)) = (k.parse::<usize>(), role.parse::<u8>(), mask.parse::<u16>()) else { return Vec::new() };
        if k >= OWN_K + owns().len() || role > 2 {
            return Vec::new();
        }
        SEEN.fetch_or(mask, Relaxed);
        SHOWN.fetch_or(1u32.checked_shl(k as u32).unwrap_or(0), Relaxed); // (the themes', past the 32: not counted)
        let last = ["impact.ttf", "georgia.ttf", "georgiai.ttf"][role as usize]; // (where the page's stacks end)
        let mut own = chain(k, role, mask);
        if kind == "chip" {
            own.truncate(1); // (a chip in Settings: the pair's name and "Aa" — its Latin file alone)
        }
        // (a colour face in the mood's colours: its palette as the mood turns it, each file a face of its own by name)
        let cols = tint.first().and_then(|m| u64::from_str_radix(m, 16).ok()).and_then(|m| tints(pair_at(k).colr, (m >> 24) as u32, m as u32 & 0xFFFFFF));
        if cols.is_some() {
            TINTED.fetch_add(1, Relaxed);
        }
        let face = |f: &'static str| -> Option<FontInsert> {
            let data = open(f)?;
            Some(match cols.as_ref().and_then(|c| recolour(data.bytes(), c)) {
                Some(b) => FontInsert { name: format!("{f} {}", tint[0]), data: FontData::from_owned(b).tweak(data.tweak.clone()), families: Vec::new() },
                None => FontInsert { name: f.to_string(), data, families: Vec::new() },
            })
        };
        let mut out: Vec<FontInsert> = own.into_iter().chain([last]).filter_map(face).collect();
        out.extend(BASE.lock().unwrap_or_else(|e| e.into_inner()).iter().map(|(name, data)| FontInsert { name: name.clone(), data: data.clone(), families: Vec::new() }));
        out
    }
}

// Settings › Lyrics font: a choice in its own pair — its name in the big face (14 px, in capitals unless that's a
// script face), "Aa" after it in the second's italic (16 px, at 70 %), 7 px apart (the page's .fonts-row)
fn chip_job(name: &str, col: Color32) -> Option<LayoutJob> {
    // (past the pairs: a theme's own; the user's own by their file's name. Anything else — Choose a font… — the row's own chip)
    let k = PAIRS.iter().chain(THEMED).position(|p| p.name == name).or_else(|| own_at(name))?;
    let fam = |role: u8| FontFamily::Name(format!("chip {k} {role} 0").into());
    let shown = if pair_at(k).script { name.to_string() } else { shown(name).to_uppercase() };
    let mut job = LayoutJob::default();
    job.append(&shown, 0., TextFormat { font_id: FontId::new(14., fam(0)), color: col, extra_letter_spacing: 0.28, ..Default::default() });
    job.append("Aa", 7., TextFormat { font_id: FontId::new(16., fam(2)), color: col.gamma_multiply(0.7), ..Default::default() });
    Some(job)
}

static CHIPS: AtomicU8 = AtomicU8::new(0); // (the row's faces: 0 not wanted yet, 1 being opened, 2 open, 3 each choice laid out in its own)

// The row's faces (each pair's two Latin files, the themes' own pairs' too), opened away from the screen's drawing the
// first time the row is laid out — they took a frame of 70 ms or more — and the row drawn in the panel's own face till
// they're open, as the page's is till its fonts have come.
fn chips_open(ctx: &egui::Context) -> bool {
    if CHIPS.compare_exchange(0, 1, Relaxed, Relaxed).is_ok() {
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            for k in 0..PAIRS.len() + THEMED.len() {
                for role in [0, 2] {
                    if let Some(f) = chain(k, role, 0).first() {
                        open(*f);
                    }
                }
            }
            for f in ["impact.ttf", "georgiai.ttf"] {
                open(f);
            }
            CHIPS.store(2, Relaxed);
            ctx.request_repaint();
        });
    }
    CHIPS.load(Relaxed) >= 2
}

// Their files open: each choice laid out once in its own faces, a few each frame — a quarter of a frame's time —, so
// the frame the row turns to them isn't the one that makes every pair's faces (18-35 ms at once); the row in the
// panel's own face till all of them are, then all at once, as it was with their files. True: they are.
fn chips_made(p: &Painter, name: &str, job: &LayoutJob) -> bool {
    if CHIPS.load(Relaxed) == 3 {
        return true;
    }
    // (the pass, a choice not made yet met in it, the time spent in it, the choices made)
    static MADE: Mutex<(u64, bool, f32, Vec<String>)> = Mutex::new((0, false, 0., Vec::new()));
    let pass = p.ctx().cumulative_pass_nr();
    let mut m = MADE.lock().unwrap_or_else(|e| e.into_inner());
    if m.0 != pass {
        if m.0 != 0 && !m.1 {
            CHIPS.store(3, Relaxed); // (every choice asked for in the pass before was made)
            return true;
        }
        (m.0, m.1, m.2) = (pass, false, 0.);
    }
    if !m.3.iter().any(|n| n == name) {
        m.1 = true;
        p.ctx().request_repaint();
        let most = p.ctx().input(|i| i.unstable_dt) * 0.25;
        if m.2 < most {
            let t = std::time::Instant::now();
            p.layout_job(job.clone());
            m.2 += t.elapsed().as_secs_f32();
            m.3.push(name.to_string());
        }
    }
    false
}

/// A choice's chip on that row: how wide (13 px either side of its words) — None till the pairs' faces are open.
pub fn chip_w(p: &Painter, name: &str) -> Option<f32> {
    own_chip(p.ctx(), name);
    let job = chips_open(p.ctx()).then(|| chip_job(name, Color32::WHITE)).flatten()?;
    chips_made(p, name, &job).then(|| p.layout_job(job).size().x + 26.)
}

/// A choice's name alone in its own face, its letters `size` high (the magazine's page of them): None till it's open.
pub fn face(p: &Painter, name: &str, size: f32, col: Color32) -> Option<Arc<egui::Galley>> {
    own_chip(p.ctx(), name);
    let mut job = chips_open(p.ctx()).then(|| chip_job(name, col)).flatten()?;
    job.sections.truncate(1);
    let s = &mut job.sections[0];
    (s.format.font_id.size, s.format.extra_letter_spacing) = (size, 0.02 * size);
    let end = s.byte_range.end.0;
    job.text.truncate(end);
    chips_made(p, name, &job).then(|| p.layout_job(job))
}

/// A choice's words, in the middle of its chip `b` (false: its faces aren't open yet).
pub fn chip(p: &Painter, name: &str, b: Rect, col: Color32) -> bool {
    let Some(job) = (CHIPS.load(Relaxed) == 3).then(|| chip_job(name, col)).flatten() else { return false }; // (chip_w's turn first)
    let g = p.layout_job(job);
    p.galley(b.center() - g.size() * 0.5, g, col);
    true
}

impl crate::App {
    /// Settings › Lyrics font: the pair in use.
    pub fn fonts_row(&self, label: &str) -> Option<String> {
        if label == EMOJI_ROW {
            return Some(self.emoji_row());
        }
        (label == "Lyrics font").then(|| pair_at(NOW.load(Relaxed)).name.to_string()) // (the one picked, a theme's own on or not)
    }

    /// A pair picked on that row: in use, and kept.
    pub fn fonts_set(&mut self, ctx: &egui::Context, label: &str, v: &str) -> bool {
        if label == EMOJI_ROW {
            self.emoji_set(ctx, v);
            return true;
        }
        if label != "Lyrics font" {
            return false;
        }
        if v == CHOOSE {
            if self.o.offscreen {
                self.say("Choose a font: Windows' file box isn't opened in a test");
                return true;
            }
            let ctx = self.ctx.clone();
            std::thread::spawn(move || {
                if let Some(f) = crate::edges::file_box("Fonts", "*.ttf;*.otf;*.woff2").into_iter().next() {
                    *CHOSEN.lock().unwrap_or_else(|e| e.into_inner()) = Some(f);
                    ctx.request_repaint();
                }
            });
            return true;
        }
        if v == REMOVE {
            let k = NOW.load(Relaxed);
            if let (true, Some(dir)) = (k >= OWN_K, DIR.get()) {
                let file = pair_at(k).name.trim_start_matches("own:");
                if let Err(e) = std::fs::remove_file(dir.join(file)) {
                    self.say(format!("That font couldn't be removed: {e}"));
                    return true;
                }
                *LISTED.lock().unwrap_or_else(|e| e.into_inner()) = None;
                GONE.lock().unwrap_or_else(|e| e.into_inner()).push(pair_at(k).name);
                pick("Poster");
                self.store.set("netherflow.font", "");
            }
            return true;
        }
        // (a font file chosen — in Windows' box, or a test's "file:<path>" —: kept in the fonts folder, then picked)
        let v = match v.strip_prefix("file:").map(|f| add(std::path::Path::new(f), f)) {
            Some(Ok(own)) => own,
            Some(Err(e)) => {
                self.say(e);
                return true;
            }
            None => v.to_string(),
        };
        if v.starts_with("own:") {
            match own_k(&v) {
                Ok(k) => {
                    NOW.store(k, Relaxed);
                    *LISTED.lock().unwrap_or_else(|e| e.into_inner()) = None; // (a file kept by the Gallery: on the row too)
                    self.store.set("netherflow.font", v);
                }
                Err(e) => self.say(e), // (one that isn't here — a preset's, sync's: the font in use kept)
            }
            return true;
        }
        if !PAIRS.iter().any(|p| p.name == v) {
            return false;
        }
        let v = v.as_str();
        pick(v);
        self.store.set("netherflow.font", if v == "Poster" { "" } else { v });
        true
    }

    /// For the tests: the pair, the scripts lyrics were drawn in (Urdu last), how many pairs have been drawn and face
    /// files opened; how many times a colour face was given a mood's colours, and the mood's now; the most rows a wrapped
    /// right-to-left line has been turned on since the last time; the last word drawn: its part still to be sung, in %
    /// of its lit colour.
    pub fn fonts_log(&self) -> Vec<String> {
        let seen = SEEN.load(Relaxed);
        let scs: Vec<String> = ALL.iter().chain([&Sc::Urdu]).filter(|s| seen & 1 << **s as u16 != 0).map(|s| format!("{s:?}").to_lowercase()).collect();
        let opened = OPENED.lock().map_or(0, |d| d.len());
        let shown = SHOWN.load(Relaxed).count_ones();
        let m = MOOD.load(Relaxed);
        vec![format!("   fonts {} | scripts {} | pairs {shown} | opened {opened} | tinted {} for #{:06x} #{:06x} | rtl rows {} | to come {} %", now().name, if scs.is_empty() { "-".to_string() } else { scs.join(" ") }, TINTED.load(Relaxed), m >> 24, m & 0xFFFFFF, TURNED.swap(0, Relaxed), COMING.load(Relaxed)), self.emoji_log()]
    }
}

// ---------- the user's own lyrics fonts (Settings › Lyrics font, after the pairs: "own:<file>") ----------
// A font file of theirs kept in the profile's fonts folder (beside the store; their app face's ui-*.ttf and emoji.ttf
// are there too, never on this row), drawn wherever a pair is: each file a pair of its own, past the themes', its one
// face for the big and second lines alike (upright: no made-up italics), Poster's moods for the scripts it lacks, then
// Windows' and the faces every text has. Read in once, as it's first picked or shown (a font egui is given stays for
// the run: a file is never a pair twice).

const OWN_K: usize = PAIRS.len() + THEMED.len(); // (the first of the user's own, past the themes' pairs)
pub const CHOOSE: &str = "Choose a font…";
pub const REMOVE: &str = "Remove this font";
static DIR: OnceLock<std::path::PathBuf> = OnceLock::new(); // (the profile's fonts folder: install)
static OWNS: Mutex<Vec<&'static Pair>> = Mutex::new(Vec::new());
static LISTED: Mutex<Option<Vec<&'static str>>> = Mutex::new(None); // (the folder's lyrics fonts, read again after a change)
static GONE: Mutex<Vec<&'static str>> = Mutex::new(Vec::new()); // (removed this run: their faces stay egui's, never picked again)
static OPENING: Mutex<Vec<String>> = Mutex::new(Vec::new()); // (the row's own fonts being opened, or tried, for their chips)
static CHOSEN: Mutex<Option<std::path::PathBuf>> = Mutex::new(None); // (a file picked in Windows' box, on its thread)

fn owns() -> Vec<&'static Pair> {
    OWNS.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

// A file's bytes as a lyrics font, with its sung line's height (its own ascent and descent, 1 to 1.4 ems) — or the
// plain words why not
fn own_face(b: Vec<u8>) -> Result<(FontData, f32), String> {
    use skrifa::MetadataProvider;
    let not = || "That file isn't a font".to_string();
    let b = if b.starts_with(b"wOF2") { woff2(&b).map_err(|_| not())? } else { b };
    let lh = {
        let f = skrifa::FontRef::new(&b).map_err(|_| not())?;
        if !f.charmap().mappings().any(|(c, _)| char::from_u32(c).is_some_and(char::is_alphabetic)) {
            return Err("That font has no letters in it".into());
        }
        let m = f.metrics(skrifa::instance::Size::unscaled(), skrifa::instance::LocationRef::default());
        ((m.ascent - m.descent) / m.units_per_em.max(1) as f32).clamp(1., 1.4)
    };
    Ok((FontData::from_owned(b), lh))
}

// The user's own font already read in, by its value: its place among the pairs (None: not read yet, or removed)
fn own_at(v: &str) -> Option<usize> {
    if GONE.lock().unwrap_or_else(|e| e.into_inner()).contains(&v) {
        return None;
    }
    OWNS.lock().unwrap_or_else(|e| e.into_inner()).iter().position(|p| p.name == v).map(|i| OWN_K + i)
}

// The user's own font by its value ("own:<file>", a bare file name in the fonts folder): its place among the pairs,
// its file read in the first time (off the lock: the screen asks for the pairs every frame)
fn own_k(v: &str) -> Result<usize, String> {
    if let Some(k) = own_at(v) {
        return Ok(k);
    }
    let file = v.strip_prefix("own:").filter(|f| std::path::Path::new(f).file_name() == Some(std::ffi::OsStr::new(f)) && !f.contains(':')).ok_or("Not a font of yours")?;
    if GONE.lock().unwrap_or_else(|e| e.into_inner()).contains(&v) {
        return Err("That font was removed".into());
    }
    let b = DIR.get().and_then(|d| std::fs::read(d.join(file)).ok()).ok_or("That font isn't on this computer")?;
    let (data, lh) = own_face(b)?;
    let mut owns = OWNS.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(i) = owns.iter().position(|p| p.name == v) {
        return Ok(OWN_K + i); // (read in meanwhile on another thread)
    }
    let name: &'static str = Box::leak(v.to_string().into_boxed_str());
    OPENED.lock().unwrap_or_else(|e| e.into_inner()).push((name, data));
    owns.push(Box::leak(Box::new(pair(name, name, name, lh, ["Tall", "Serif"]))));
    Ok(OWN_K + owns.len() - 1)
}

// An own font's chip: its face read in on a thread the first time it's shown (a big font took a frame or more), the
// panel's face till then — and for good where it won't open
fn own_chip(ctx: &egui::Context, name: &str) {
    if !name.starts_with("own:") || own_at(name).is_some() {
        return;
    }
    let mut opening = OPENING.lock().unwrap_or_else(|e| e.into_inner());
    if !opening.iter().any(|n| n == name) {
        opening.push(name.to_string());
        let (ctx, name) = (ctx.clone(), name.to_string());
        std::thread::spawn(move || {
            if own_k(&name).is_ok() {
                ctx.request_repaint();
            }
        });
    }
}

// A font file chosen: kept in the fonts folder under `file`'s name (the same file there already: that one; another of
// its name: a free name), its value given back. A file that isn't a font, or has no letters: refused, nothing kept.
pub(crate) fn add(path: &std::path::Path, file: &str) -> Result<String, String> {
    let b = std::fs::read(path).map_err(|e| format!("That file couldn't be read: {e}"))?;
    own_face(b.clone())?;
    let dir = DIR.get().ok_or("No profile folder to keep it in")?;
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let file = std::path::Path::new(file);
    let stem = file.file_stem().map_or("Font".into(), |s| s.to_string_lossy().into_owned());
    let ext = file.extension().map_or("ttf".into(), |s| s.to_string_lossy().to_lowercase());
    let stem = if stem.to_lowercase().starts_with("ui-") || stem.eq_ignore_ascii_case("emoji") { format!("Lyrics {stem}") } else { stem }; // (not taken for the app's face)
    for n in 1.. {
        let name = if n == 1 { format!("{stem}.{ext}") } else { format!("{stem} {n}.{ext}") };
        match std::fs::read(dir.join(&name)) {
            Ok(there) if there == b => return Ok(format!("own:{name}")),
            Ok(_) => continue,
            Err(_) if owns().iter().any(|p| p.name == format!("own:{name}")) => continue, // (removed this run: its face is still egui's)
            Err(_) => {
                std::fs::write(dir.join(&name), &b).map_err(|e| format!("That font couldn't be kept: {e}"))?;
                *LISTED.lock().unwrap_or_else(|e| e.into_inner()) = None;
                return Ok(format!("own:{name}"));
            }
        }
    }
    unreachable!()
}

// A choice's name on its chip: the user's own by their file's name, without its kind
fn shown(name: &str) -> &str {
    let Some(f) = name.strip_prefix("own:") else { return name };
    f.rsplit_once('.').map_or(f, |x| x.0)
}

/// The Lyrics font row's choices: the pairs, the user's own fonts (those that open), Choose a font…, and Remove this
/// font while one of theirs is in use (settings.rs).
pub fn row_names(pairs: &'static [&'static str]) -> &'static [&'static str] {
    let mut listed = LISTED.lock().unwrap_or_else(|e| e.into_inner());
    let own = listed.get_or_insert_with(|| {
        let mut v: Vec<String> = DIR.get().and_then(|d| std::fs::read_dir(d).ok()).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| {
            let l = n.to_lowercase();
            !l.starts_with("ui-") && l != "emoji.ttf" && [".ttf", ".otf", ".woff2"].iter().any(|x| l.ends_with(x))
        }).map(|n| format!("own:{n}")).collect();
        v.sort_by_key(|n| n.to_lowercase());
        v.into_iter().map(|n| &*Box::leak(n.into_boxed_str())).collect() // (names only: a file is read as it's picked or its chip shown)
    });
    let mut names: Vec<&'static str> = pairs.to_vec();
    names.extend(own.iter().copied());
    names.push(CHOOSE);
    if NOW.load(Relaxed) >= OWN_K {
        names.push(REMOVE);
    }
    crate::pfind::names(names)
}

impl crate::App {
    /// (each frame) A font file picked in Windows' box: kept and picked, as a choice on the row is.
    pub fn fonts_chosen(&mut self) {
        self.emoji_chosen();
        let Some(f) = CHOSEN.lock().unwrap_or_else(|e| e.into_inner()).take() else { return };
        let ctx = self.ctx.clone();
        self.fonts_set(&ctx, "Lyrics font", &format!("file:{}", f.display()));
    }
}

// ---------- the user's own emoji fonts (Settings › Emoji font, the Gallery's Emoji tab: "own:<file>") ----------
// A font file of theirs kept in the profile's fonts/emoji/ folder (never their hand-placed fonts/emoji.ttf: that one
// is the app's own emoji while it's there), every emoji drawn from it — egui's text everywhere and Extreme lyrics'
// pictures —, Windows' own after it for any it lacks. "netherflow.emoji": "" (the app's own) or "own:<file>".

pub const EMOJI_ROW: &str = "Emoji font";
pub const EMOJI_APP: &str = "The app's own";
pub const EMOJI_CHOOSE: &str = "Choose an emoji font…";
pub const EMOJI_REMOVE: &str = "Remove this font";
static EMOJI_NOW: Mutex<String> = Mutex::new(String::new()); // (the value in use: "" or "own:<file>")
static EMOJI_LISTED: Mutex<Option<Vec<&'static str>>> = Mutex::new(None); // (the emoji folder's files: emoji_kept)
static EMOJI_CHOSEN: Mutex<Option<Result<String, String>>> = Mutex::new(None); // (a file picked in Windows' box: kept on its thread)
static EMOJI_GONE: Mutex<Vec<std::path::PathBuf>> = Mutex::new(Vec::new()); // (removed ones, deleted once egui lets go of them)

fn emoji_dir() -> Option<std::path::PathBuf> {
    DIR.get().map(|d| d.join("emoji"))
}

// A font's bytes as an emoji font — or the plain words why not: a file that isn't a font, or one whose emoji would all
// draw blank (SVG pictures alone, no shapes under them: what egui can't show). Which emoji font is the user's own
// choice (their word of 20 Dec): any other is kept, its emoji drawn as it has them — in colour (CBDT, sbix, COLR) or in
// one colour —, Windows' own for any it lacks.
fn emoji_face(b: &[u8]) -> Result<(), String> {
    use skrifa::raw::TableProvider;
    use skrifa::{outline::DrawSettings, prelude::*};
    let f = skrifa::FontRef::new(b).map_err(|_| "That file isn't a font".to_string())?;
    if f.cbdt().is_err() && f.sbix().is_err() && f.colr().is_err() && f.svg().is_ok() {
        // (the first of a few common emoji it has, as a shape: none of them in it, Windows' own draws them)
        let cm = f.charmap();
        if let Some(id) = ['\u{1F600}', '\u{2764}', '\u{1F3B5}', '\u{1F525}'].iter().find_map(|&c| cm.map(c).filter(|&g| g != skrifa::GlyphId::NOTDEF)) {
            let mut pen = Pen { o: egui::Pos2::ZERO, at: egui::Pos2::ZERO, lines: Vec::new() };
            let drawn = f.outline_glyphs().get(id).is_some_and(|g| g.draw(DrawSettings::unhinted(Size::new(64.), LocationRef::default()), &mut pen).is_ok());
            if !drawn || pen.lines.is_empty() {
                return Err("This emoji font draws its pictures in a way the app can't show yet".into());
            }
        }
    }
    Ok(())
}

// An emoji font file, checked: mapped, not read in (a 238 MB one: only the pictures drawn are read — read_emoji), a
// WOFF2 one unpacked
fn emoji_open(path: &std::path::Path) -> Result<FontData, String> {
    let file = std::fs::File::open(path).map_err(|e| format!("That file couldn't be read: {e}"))?;
    // SAFETY: only read; Windows keeps a mapped file from being changed or deleted (Remove: EMOJI_GONE)
    let map = unsafe { memmap2::Mmap::map(&file) }.map_err(|e| format!("That file couldn't be read: {e}"))?;
    let data = if map.starts_with(b"wOF2") { FontData::from_owned(woff2(&map).map_err(|_| "That file isn't a font".to_string())?) } else { FontData::from_blob(Arc::new(map), 0) };
    emoji_face(data.bytes())?;
    Ok(data)
}

// The file of a value "own:<file>" in the emoji folder (a bare file name only)
fn emoji_file(v: &str) -> Option<std::path::PathBuf> {
    Some(emoji_dir()?.join(emoji_name(v)?))
}

fn emoji_name(v: &str) -> Option<&str> {
    v.strip_prefix("own:").filter(|f| !f.is_empty() && std::path::Path::new(f).file_name() == Some(std::ffi::OsStr::new(f)) && !f.contains(':'))
}

// An emoji font file chosen: kept in the emoji folder (the same file there already: that one; another of its name, any
// kind, or one of the row's own words: a free name), its value given back. Not an emoji font egui can draw: refused,
// nothing kept. (Big files: run off the page's thread — emoji_set's Choose.)
fn emoji_add(dir: &std::path::Path, path: &std::path::Path) -> Result<String, String> {
    emoji_open(path)?;
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let len = std::fs::metadata(path).map_or(0, |m| m.len());
    let map = |p: &std::path::Path| std::fs::File::open(p).and_then(|f| unsafe { memmap2::Mmap::map(&f) }).ok(); // SAFETY: only read
    let same = |p: &std::path::Path| std::fs::metadata(p).is_ok_and(|m| m.len() == len) && map(p).zip(map(path)).is_some_and(|(a, b)| *a == *b);
    let there: Vec<std::path::PathBuf> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).collect();
    let gone = EMOJI_GONE.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let stem = path.file_stem().map_or("Emoji".into(), |s| s.to_string_lossy().into_owned());
    let ext = path.extension().map_or("ttf".into(), |s| s.to_string_lossy().to_lowercase());
    for n in 1.. {
        let s = if n == 1 { stem.clone() } else { format!("{stem} {n}") };
        if [EMOJI_APP, EMOJI_CHOOSE, EMOJI_REMOVE].iter().any(|w| w.eq_ignore_ascii_case(&s)) {
            continue;
        }
        let clash: Vec<_> = there.iter().filter(|p| p.file_stem().is_some_and(|x| x.to_string_lossy().eq_ignore_ascii_case(&s))).collect();
        if let Some(p) = clash.iter().find(|p| !gone.contains(p) && same(p)) {
            return Ok(format!("own:{}", p.file_name().unwrap_or_default().to_string_lossy()));
        }
        if clash.is_empty() {
            let name = format!("{s}.{ext}");
            std::fs::copy(path, dir.join(&name)).map_err(|e| format!("That font couldn't be kept: {e}"))?;
            return Ok(format!("own:{name}"));
        }
    }
    unreachable!()
}

/// The user's kept emoji fonts, by their values ("own:<file>"), in their names' order (the folder read again after a
/// change: emoji_set).
pub fn emoji_kept() -> Vec<String> {
    EMOJI_LISTED.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(|| {
    let mut v: Vec<String> = emoji_dir().and_then(|d| std::fs::read_dir(d).ok()).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| {
        let l = n.to_lowercase();
        [".ttf", ".otf", ".woff2"].iter().any(|x| l.ends_with(x))
    }).filter(|n| emoji_dir().is_none_or(|d| !EMOJI_GONE.lock().unwrap_or_else(|e| e.into_inner()).contains(&d.join(n)))).map(|n| format!("own:{n}")).collect();
    v.sort_by_key(|n| n.to_lowercase());
    v.into_iter().map(|n| &*Box::leak(n.into_boxed_str())).collect()
    }).iter().map(|n| n.to_string()).collect()
}

/// Settings › Emoji font's choices: The app's own, the user's kept ones by name, Choose an emoji font…, and Remove this
/// font while one of theirs is in use.
pub fn emoji_names() -> &'static [&'static str] {
    let mut names: Vec<&'static str> = vec![EMOJI_APP];
    let kept = EMOJI_LISTED.lock().unwrap_or_else(|e| e.into_inner()).clone();
    names.extend(kept.unwrap_or_else(|| {
        emoji_kept();
        EMOJI_LISTED.lock().unwrap_or_else(|e| e.into_inner()).clone().unwrap_or_default()
    }).into_iter().map(shown));
    names.push(EMOJI_CHOOSE);
    if !EMOJI_NOW.lock().unwrap_or_else(|e| e.into_inner()).is_empty() {
        names.push(EMOJI_REMOVE);
    }
    crate::pfind::names(names)
}

// The emoji font given to egui in the place of the one before (None: the hand-placed emoji.ttf, or none — Windows'
// own): every family's "own-emoji" swapped, egui's fonts rebuilt once
fn emoji_use(ctx: &egui::Context, data: Option<FontData>) {
    let data = data.or_else(|| OWN_EMOJI.get().cloned());
    let mut f = ctx.fonts(|f| f.definitions().clone()); // (the fonts added since install kept: about.rs')
    let put = |list: &mut Vec<String>| {
        list.retain(|n| n != "own-emoji");
        if data.is_some() {
            let at = list.iter().position(|n| n == "seguiemj.ttf").unwrap_or(list.len());
            list.insert(at, "own-emoji".into());
        }
    };
    f.font_data.remove("own-emoji");
    for list in f.families.values_mut() {
        put(list);
    }
    let mut base: Vec<String> = BASE.lock().unwrap_or_else(|e| e.into_inner()).iter().map(|b| b.0.clone()).collect();
    put(&mut base);
    if let Some(d) = &data {
        f.font_data.insert("own-emoji".into(), Arc::new(d.clone()));
    }
    *BASE.lock().unwrap_or_else(|e| e.into_inner()) = base.iter().filter_map(|n| Some((n.clone(), (**f.font_data.get(n)?).clone()))).collect();
    *EMOJI.lock().unwrap_or_else(|e| e.into_inner()) = data;
    EMOJI_GEN.fetch_add(1, Relaxed);
    ctx.set_fonts(f);
}

/// (at start, before install) The emoji font kept ("netherflow.emoji"): install puts it in use; one that's gone or
/// broken: the app's own.
pub fn emoji_start(v: &str) {
    *EMOJI_NOW.lock().unwrap_or_else(|e| e.into_inner()) = v.to_string();
}

impl crate::App {
    /// Settings › Emoji font: the one in use, by name.
    pub fn emoji_row(&self) -> String {
        let now = EMOJI_NOW.lock().unwrap_or_else(|e| e.into_inner()).clone();
        if now.is_empty() { EMOJI_APP.to_string() } else { shown(&now).to_string() }
    }

    /// The one way an emoji font is chosen (Settings › Emoji font, the Gallery's Emoji tab): "" or "The app's own",
    /// "own:<file>" (kept in the emoji folder), a kept one's name, "file:<path>" (Windows' box, or a test's), Choose an
    /// emoji font…, Remove this font. In use and kept: true; refused (said why, the one in use kept): false.
    pub fn emoji_set(&mut self, ctx: &egui::Context, v: &str) -> bool {
        *EMOJI_LISTED.lock().unwrap_or_else(|e| e.into_inner()) = None; // (a file kept, removed, or put there by the Gallery)
        if v == EMOJI_CHOOSE {
            if self.o.offscreen {
                self.say("Choose an emoji font: Windows' file box isn't opened in a test");
                return false;
            }
            let ctx = self.ctx.clone();
            std::thread::spawn(move || {
                if let Some(f) = crate::edges::file_box("Fonts", "*.ttf;*.otf;*.woff2").into_iter().next() {
                    let kept = emoji_dir().ok_or("No profile folder to keep it in".to_string()).and_then(|d| emoji_add(&d, &f));
                    *EMOJI_CHOSEN.lock().unwrap_or_else(|e| e.into_inner()) = Some(kept);
                    ctx.request_repaint();
                }
            });
            return false;
        }
        let now = EMOJI_NOW.lock().unwrap_or_else(|e| e.into_inner()).clone();
        if v == EMOJI_REMOVE {
            let Some(path) = emoji_file(&now) else { return false };
            emoji_use(ctx, None); // (let go of it first)
            *EMOJI_NOW.lock().unwrap_or_else(|e| e.into_inner()) = String::new();
            self.store.set("netherflow.emoji", "");
            EMOJI_GONE.lock().unwrap_or_else(|e| e.into_inner()).push(path); // (deleted once egui has let go of it: emoji_chosen)
            return true;
        }
        let v = match v.strip_prefix("file:").map(|f| emoji_dir().ok_or("No profile folder to keep it in".to_string()).and_then(|d| emoji_add(&d, std::path::Path::new(f)))) {
            Some(Ok(own)) => own,
            Some(Err(e)) => {
                self.say(e);
                return false;
            }
            None if v == EMOJI_APP => String::new(),
            None if v.is_empty() || v.starts_with("own:") => v.to_string(),
            None => match emoji_kept().into_iter().find(|k| shown(k) == v) {
                Some(k) => k,
                None => return false,
            },
        };
        if v.is_empty() {
            emoji_use(ctx, None);
        } else {
            let read = emoji_file(&v).filter(|p| p.exists()).ok_or("That emoji font isn't on this computer".to_string()).and_then(|p| emoji_open(&p));
            match read {
                Ok(d) => emoji_use(ctx, Some(d)),
                Err(e) => {
                    self.say(e);
                    return false;
                }
            }
        }
        *EMOJI_NOW.lock().unwrap_or_else(|e| e.into_inner()) = v.clone();
        self.store.set("netherflow.emoji", v);
        true
    }

    /// (each frame) An emoji font picked in Windows' box: kept and in use.
    /// A removed one's file deleted once egui's fonts let go of it (Windows won't delete a mapped file).
    pub fn emoji_chosen(&mut self) {
        EMOJI_GONE.lock().unwrap_or_else(|e| e.into_inner()).retain(|p| std::fs::remove_file(p).is_err() && p.exists()); // ponytail: one left when the app quits first stays in the folder
        let Some(kept) = EMOJI_CHOSEN.lock().unwrap_or_else(|e| e.into_inner()).take() else { return };
        match kept {
            Ok(v) => {
                let ctx = self.ctx.clone();
                self.emoji_set(&ctx, &v);
            }
            Err(e) => self.say(e),
        }
    }

    /// For the tests: the emoji font in use.
    pub fn emoji_log(&self) -> String {
        let now = EMOJI_NOW.lock().unwrap_or_else(|e| e.into_inner()).clone();
        format!("   emoji {} | changed {}", if now.is_empty() { "-" } else { &now }, emoji_gen())
    }
}

/// The page's ghost words (.msg.ghost: clear letters, only a line round each): the lines round every letter of `g`, laid
/// out in the poster face at `size` points from `top_left` — None if a letter isn't in that face.
pub fn outlines(g: &egui::Galley, top_left: egui::Pos2, size: f32) -> Option<Vec<Vec<egui::Pos2>>> {
    let mut lines = Vec::new();
    for row in &g.rows {
        for gl in row.row.glyphs.iter().filter(|gl| !gl.chr.is_whitespace()) {
            lines.extend(letter(gl.chr, size, top_left + row.pos.to_vec2() + gl.pos.to_vec2())?);
        }
    }
    Some(lines)
}

/// One letter of the poster face as closed lines, `size` points, the start of its baseline at `o` (its curves cut in
/// steps of about 3 points).
fn letter(ch: char, size: f32, o: egui::Pos2) -> Option<Vec<Vec<egui::Pos2>>> {
    use skrifa::{outline::DrawSettings, prelude::*};
    static POSTER: std::sync::OnceLock<Vec<Vec<u8>>> = std::sync::OnceLock::new();
    let files = POSTER.get_or_init(|| FACES.iter().find(|f| f.0 == "poster").map_or(Vec::new(), |f| f.1.iter().filter_map(|n| woff2(file(n)?).ok()).collect()));
    let (font, id) = files.iter().filter_map(|b| FontRef::new(b).ok()).find_map(|f| f.charmap().map(ch).map(|id| (f, id)))?;
    let mut pen = Pen { o, at: o, lines: Vec::new() };
    font.outline_glyphs().get(id)?.draw(DrawSettings::unhinted(Size::new(size), LocationRef::default()), &mut pen).ok()?;
    Some(pen.lines)
}

struct Pen {
    o: egui::Pos2,
    at: egui::Pos2,
    lines: Vec<Vec<egui::Pos2>>,
}

impl Pen {
    fn to(&mut self, x: f32, y: f32, curve: impl Fn(f32) -> egui::Pos2, long: f32) {
        let n = (long / 3.).ceil().clamp(1., 32.) as usize;
        let line = self.lines.last_mut().expect("a letter's line starts with a move");
        line.extend((1..n).map(|k| curve(k as f32 / n as f32)));
        self.at = self.o + egui::vec2(x, -y);
        line.push(self.at);
    }
}

impl skrifa::outline::OutlinePen for Pen {
    fn move_to(&mut self, x: f32, y: f32) {
        self.at = self.o + egui::vec2(x, -y);
        self.lines.push(vec![self.at]);
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.to(x, y, |_| egui::Pos2::ZERO, 0.);
    }
    fn quad_to(&mut self, cx: f32, cy: f32, x: f32, y: f32) {
        let (a, c, b) = (self.at, self.o + egui::vec2(cx, -cy), self.o + egui::vec2(x, -y));
        let long = (c - a).length() + (b - c).length();
        self.to(x, y, |t| a + (c - a) * (2. * t * (1. - t)) + (b - a) * (t * t), long);
    }
    fn curve_to(&mut self, c0x: f32, c0y: f32, c1x: f32, c1y: f32, x: f32, y: f32) {
        let (a, c0, c1, b) = (self.at, self.o + egui::vec2(c0x, -c0y), self.o + egui::vec2(c1x, -c1y), self.o + egui::vec2(x, -y));
        let long = (c0 - a).length() + (c1 - c0).length() + (b - c1).length();
        let k = |t: f32| (1. - t) * (1. - t) * (1. - t);
        self.to(x, y, |t| (a.to_vec2() * k(t) + c0.to_vec2() * (3. * t * (1. - t) * (1. - t)) + c1.to_vec2() * (3. * t * t * (1. - t)) + b.to_vec2() * (t * t * t)).to_pos2(), long);
    }
    fn close(&mut self) {
        // (a line drawn closed: its last point, back where it started, not twice)
        if let Some(l) = self.lines.last_mut().filter(|l| l.len() > 1 && l[0].distance(l[l.len() - 1]) < 0.01) {
            l.pop();
        }
    }
}

#[cfg(test)]
mod tests {

    // The user's own lyrics font: kept in the fonts folder, picked, read back, shown in the scripts it lacks by Poster's
    // moods; refused when it isn't a font or has no letters; Poster where its file isn't
    #[test]
    fn own_fonts_kept_and_read_back() {
        let dir = std::env::temp_dir().join(format!("nf-own-fonts-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        DIR.set(dir.join("fonts")).unwrap();
        let win = win_like(&dir);
        let arial = super::add(&win.join("arial.ttf"), "arial.ttf").unwrap();
        assert_eq!(arial, "own:arial.ttf");
        assert_eq!(super::add(&win.join("arial.ttf"), "arial.ttf").unwrap(), arial, "the same file: kept once");
        let other = dir.join("other");
        std::fs::create_dir_all(&other).unwrap();
        std::fs::copy(win.join("bahnschrift.ttf"), other.join("arial.ttf")).unwrap();
        assert_eq!(super::add(&other.join("arial.ttf"), "arial.ttf").unwrap(), "own:arial 2.ttf", "another of its name: a free name");
        std::fs::write(other.join("Anton.woff2"), file("Anton-400-latin.woff2").unwrap()).unwrap();
        assert_eq!(super::add(&other.join("Anton.woff2"), "Anton.woff2").unwrap(), "own:Anton.woff2");
        std::fs::write(other.join("notes.ttf"), b"hello").unwrap();
        assert_eq!(super::add(&other.join("notes.ttf"), "notes.ttf").unwrap_err(), "That file isn't a font");
        assert_eq!(super::add(&win.join("marlett.ttf"), "marlett.ttf").unwrap_err(), "That font has no letters in it");
        assert!(!dir.join("fonts/notes.ttf").exists() && !dir.join("fonts/marlett.ttf").exists(), "refused: nothing kept");
        // (by own_k, not pick: the pair in use is every test's, and they run at once)
        let k = own_k(&arial).unwrap();
        assert!(k >= OWN_K && pair_at(k).name == arial && (1. ..=1.4).contains(&pair_at(k).lh));
        assert_eq!(pair_k(&arial), k);
        let ch = chain(k, 0, 1 << Sc::Deva as u16);
        assert_eq!(ch[0], arial);
        assert!(ch.iter().any(|f| mood_face(pair_at(k).sc[0], Sc::Deva, false) == Some(*f)), "Hindi: Poster's mood's face after it");
        let second = chain(k, 2, 0);
        assert_eq!(second[0], arial, "the second line: the same face, upright");
        assert!(second[1..].iter().all(|f| style(PAIRS[0].second, false).contains(f)), "then Poster's, for letters it lacks");
        let row = row_names(&["Poster"]);
        assert_eq!(row[..5], ["Poster", "own:Anton.woff2", "own:arial 2.ttf", "own:arial.ttf", CHOOSE]);
        assert_eq!(super::shown("own:arial 2.ttf"), "arial 2");
        for v in ["own:gone.ttf", "own:../arial.ttf", "own:C:arial.ttf", "own:"] {
            assert!(own_k(v).is_err(), "{v}");
            assert_eq!(pair_k(v), 0, "{v}: Poster");
        }
        // (removed, then another file of that name chosen in the same run: a name of its own, never the old face)
        std::fs::remove_file(dir.join("fonts/arial.ttf")).unwrap();
        GONE.lock().unwrap().push(pair_at(k).name);
        assert!(own_k(&arial).is_err(), "a removed font isn't picked again");
        assert_eq!(super::add(&win.join("arial.ttf"), "arial.ttf").unwrap(), "own:arial 3.ttf");
        // (named as the user's own faces are — the Gallery's "Emoji", "ui-…": kept under another name, theirs untouched)
        assert_eq!(super::add(&win.join("arial.ttf"), "Emoji.ttf").unwrap(), "own:Lyrics Emoji.ttf");
        assert_eq!(super::add(&win.join("arial.ttf"), "ui-Sample.ttf").unwrap(), "own:Lyrics ui-Sample.ttf");
        let _ = std::fs::remove_dir_all(&dir);
    }

    // Windows' own fonts folder; elsewhere one made in `dir` of the tests' and the app's own faces under those names —
    // arial a plain face, bahnschrift another, marlett one with no letters
    fn win_like(dir: &std::path::Path) -> std::path::PathBuf {
        if cfg!(windows) {
            return win_fonts();
        }
        let (w, pc) = (dir.join("win-like"), std::path::Path::new(env!("CARGO_MANIFEST_DIR")));
        std::fs::create_dir_all(&w).unwrap();
        for (from, to) in [("tests/font-added.ttf", "arial.ttf"), ("assets/fonts/AbrilFatface-Regular.ttf", "bahnschrift.ttf"), ("tests/emoji-test.ttf", "marlett.ttf")] {
            std::fs::copy(pc.join(from), w.join(to)).unwrap();
        }
        w
    }
    use super::*;

    // every face built in opens, and reads as a font with its letters in it (and how long that takes, each: they're
    // opened as they're first drawn)
    #[test]
    fn faces_open() {
        let t0 = std::time::Instant::now();
        let mut slowest = (0f64, "");
        for (name, b) in FILES {
            let t = std::time::Instant::now();
            let ttf = if name.ends_with(".woff2") { woff2(b).unwrap_or_else(|e| panic!("{name}: {e}")) } else { b.to_vec() };
            let ms = t.elapsed().as_secs_f64() * 1000.;
            if ms > slowest.0 {
                slowest = (ms, name);
            }
            let tables = u16::from_be_bytes([ttf[4], ttf[5]]) as usize;
            assert!(tables >= 9, "{name}: {tables} tables");
            for t in 0..tables {
                let r = &ttf[12 + t * 16..28 + t * 16];
                let (at, len) = (u32::from_be_bytes(r[8..12].try_into().unwrap()) as usize, u32::from_be_bytes(r[12..16].try_into().unwrap()) as usize);
                assert!(at + len <= ttf.len(), "{name}: a table past the end");
            }
        }
        println!("{} files opened in {:.0} ms; the slowest {:.1} ms ({})", FILES.len(), t0.elapsed().as_secs_f64() * 1000., slowest.0, slowest.1);
        // (the screens' own, and every file a pair or a mood names, built in)
        for name in FACES.iter().flat_map(|f| f.1.iter()).chain(FAMS.iter().flat_map(|f| f.1.iter().chain(f.2.iter()))).chain(MOODS.iter().flat_map(|m| m.1.iter().flat_map(|x| [&x.1, &x.2]))) {
            assert!(name.is_empty() || file(name).is_some(), "{name} isn't built in");
        }
    }

    // every pair: its two faces found, and a face for every script India's faces cover, in each of its three uses
    #[test]
    fn pairs_have_their_faces() {
        assert_eq!(PAIRS.len(), 32);
        for (k, p) in PAIRS.iter().enumerate() {
            for role in 0..3u8 {
                let own = chain(k, role, 0);
                assert!(!own.is_empty(), "{}: no face {role}", p.name);
                for sc in [Sc::Deva, Sc::Beng, Sc::Guru, Sc::Gujr, Sc::Taml, Sc::Telu, Sc::Knda, Sc::Mlym, Sc::Arab] {
                    assert_eq!(chain(k, role, 1 << sc as u16).len(), own.len() + 1, "{}: nothing for {sc:?}", p.name);
                }
                // (Odia and Sinhala: no face of the page's — the system's; Urdu: Nastaliq before the mood's Arabic face)
                assert_eq!(chain(k, role, 1 << Sc::Orya as u16), own);
                assert_eq!(chain(k, role, 1 << Sc::Urdu as u16 | 1 << Sc::Arab as u16)[own.len()], "NotoNastaliqUrdu-400-arabic.woff2");
            }
        }
        // the page's own examples: Vogue's Hindi in Rozha One (Didone), its accent word in Tiro's italic (Serif); Neon's
        // Tamil goes Soft; Bubble's Telugu, Fat having none, goes on to Round's; Arcade's Hindi, Pixel having none, is
        // Tech's
        assert_eq!(chain(1, 0, 1)[1], "RozhaOne-400-devanagari.woff2");
        assert_eq!(chain(1, 2, 1)[1], "TiroDevanagariHindi-400i-devanagari.woff2");
        assert_eq!(chain(2, 0, 1 << Sc::Taml as u16)[2], "BalooThambi2-500-tamil.woff2");
        assert_eq!(chain(10, 0, 1 << Sc::Telu as u16)[2], "BalooTammudu2-800-telugu.woff2");
        assert_eq!(chain(3, 0, 1)[1], "Sarpanch-800-devanagari.woff2");
        // (Letter's second, Xanh Mono, is italic only: upright it's the italic)
        assert_eq!(chain(30, 1, 0), chain(30, 2, 0));
    }

    // past the 32: each theme's pair in its own faces — none taken for another
    #[test]
    fn the_themes_past_the_pairs() {
        for (t, p) in THEMED.iter().enumerate() {
            assert_eq!(pair_at(PAIRS.len() + t).name, p.name);
            assert_eq!(chain(PAIRS.len() + t, 0, 0), style(p.big, false));
        }
    }

    // a line's script as the page tells it, and every script in a line that mixes them: each its own face
    #[test]
    fn scripts_in_a_line() {
        assert_eq!(script("Crystal clear"), None);
        assert_eq!(script("तेरी आँखों में"), Some(Sc::Deva));
        assert_eq!(script("Hello দুনিয়া"), Some(Sc::Beng));
        assert_eq!(script("।। நன்றி"), Some(Sc::Taml)); // (a danda belongs to no one script)
        assert_eq!(script("قلبي يغني"), Some(Sc::Arab));
        assert_eq!(script("میرا دل گاتا ہے"), Some(Sc::Urdu));
        assert_eq!(scripts("Hello दुनिया, வணக்கம்"), 1 << Sc::Deva as u16 | 1 << Sc::Taml as u16);
        assert_eq!(scripts("میرا دل گاتا ہے"), 1 << Sc::Arab as u16 | 1 << Sc::Urdu as u16);
        assert_eq!(scripts("میرا دل"), 1 << Sc::Arab as u16); // (none of Urdu's own letters: the page calls it Arabic too)
        assert_eq!(scripts("Crystal clear ★"), 0);
        // the line's faces, each script's after the pair's own, in the pair's moods: Poster's big face is Tall
        let c = chain(0, 0, scripts("Hello दुनिया, வணக்கம்"));
        assert_eq!(c[c.len() - 2..], ["AnekDevanagari-800-w75-devanagari.woff2", "AnekTamil-800-w75-tamil.woff2"]);
        // (and the taller scripts get their room)
        pick("Poster");
        assert_eq!((cur_lh("Crystal clear"), cur_lh("నా హృదయం"), cur_lh("میرا دل گاتا ہے")), (1.02, 1.45, 1.9));
    }

    // the runs of each script in a line, where DirectWrite counts them (the lyrics overlay's own faces), and each
    // script's face for a pair: Poster's moods, Urdu's Nastaliq; none for Odia and Sinhala
    #[test]
    fn runs_and_their_faces() {
        assert!(runs("Crystal clear").is_empty());
        assert_eq!(runs("Hello दुनिया, I love you"), [(Sc::Deva, 6, 6)]);
        assert_eq!(runs("नमस्ते வணக்கம் hello"), [(Sc::Deva, 0, 6), (Sc::Taml, 7, 7)]);
        assert_eq!(runs("तेरी आँखों में।"), [(Sc::Deva, 0, 4), (Sc::Deva, 5, 5), (Sc::Deva, 11, 4)]); // (a danda in its word's run)
        assert_eq!(runs("میرا دل"), [(Sc::Arab, 0, 4), (Sc::Arab, 5, 2)]);
        assert_eq!(runs("میرا دل گاتا ہے").iter().map(|r| r.0).collect::<Vec<_>>(), [Sc::Urdu; 4]);
        assert_eq!(runs("😀 नया"), [(Sc::Deva, 3, 3)]); // (an emoji's two units counted)
        let f = script_faces(0);
        assert_eq!((f[Sc::Deva as usize], f[Sc::Taml as usize]), (Some("AnekDevanagari-800-w75-devanagari.woff2"), Some("AnekTamil-800-w75-tamil.woff2")));
        assert_eq!((f[Sc::Urdu as usize], f[Sc::Orya as usize], f[Sc::Sinh as usize]), (Some("NotoNastaliqUrdu-400-arabic.woff2"), None, None));
        let c = chain(0, 0, scripts("नमस्ते வணக்கம்"));
        assert!(c.contains(&f[Sc::Deva as usize].unwrap()) && c.contains(&f[Sc::Taml as usize].unwrap()), "the song page's own");
    }

    // a poster word in letters the poster face lacks: each in a face that has it (Cyrillic everywhere; Windows' own have more)
    #[test]
    fn a_poster_word_in_any_letters() {
        for t in ["ОЛЕНА", "ΕΛΕΝΗ", "美咲", "かな", "지민", "刘诗"].into_iter().take(if cfg!(windows) { 6 } else { 1 }) {
            let f = poster(None, t);
            assert!(t.chars().all(|c| f.iter().any(|f| has(f, c))) && f.len() == poster(None, "A").len() + 1, "{t}: in one face more");
        }
    }

    // a mixed line laid out: each run in its own face — Latin in the pair's, Hindi and Tamil in their moods'
    #[test]
    fn a_mixed_line_is_split_into_runs() {
        let mut fonts = eframe::epaint::text::Fonts::new(Default::default(), FontDefinitions::default()).with_font_providers(vec![Arc::new(Lyrics)]);
        let mut view = fonts.with_pixels_per_point(1.);
        let g = view.layout_no_wrap("Hi दुनिया வணக்கம்".to_string(), FontId::new(40., FontFamily::Name("lyr 0 0 33".into())), Color32::WHITE);
        let opened: Vec<&str> = OPENED.lock().unwrap().iter().map(|x| x.0).collect();
        for want in ["Anton-400-latin.woff2", "AnekDevanagari-800-w75-devanagari.woff2", "AnekTamil-800-w75-tamil.woff2"] {
            assert!(opened.contains(&want), "{want} not opened: {opened:?}");
        }
        assert!(g.size().x > 200., "{:?}", g.size());
        // (no face of another pair opened for it)
        assert!(!opened.iter().any(|f| f.starts_with("Abril")), "{opened:?}");
    }

    // a wrapped line's rows as written (ui.rs' rows, what's turned round in a right-to-left one, and the sheet's rows):
    // Arabic and Hindi by their words — their glyphs read back don't say them —, English and Japanese (no spaces: broken
    // between its letters) by their glyphs
    #[test]
    fn wrapped_rows_say_their_words() {
        let mut fonts = eframe::epaint::text::Fonts::new(Default::default(), FontDefinitions::default()).with_font_providers(vec![Arc::new(Lyrics)]);
        let mut view = fonts.with_pixels_per_point(1.);
        for s in ["قلبي يغني الليلة يا حبيبي في كل مكان", "तेरी आँखों में सपने हैं और दिल में प्यार", "Morning light on the window pane", "あさのひかりまどのそときっとまたあえる"] {
            let g = view.layout(s.to_string(), FontId::new(40., FontFamily::Name(format!("lyr 0 0 {}", scripts(s)).into())), Color32::WHITE, 300.);
            let rows = crate::ui::rows(&g, s);
            assert!(rows.len() > 1 && rows.len() == g.rows.len(), "{s}: {rows:?}");
            assert_eq!(rows.join(if s.contains(' ') { " " } else { "" }), s);
        }
    }

    // the colour faces in a mood's colours, as the page's moodPalette turns them (its own toLch and fromLch run under node
    // for Ember, Ruby and Mono: the values here), and written into the face's palette — read back as a font is read
    #[test]
    fn colour_faces_take_the_moods_colours() {
        use skrifa::raw::TableProvider;
        let colr = |name: &str| PAIRS.iter().find(|p| p.name == name).unwrap().colr;
        let (ember, ruby, mono) = ((0xff4a1c, 0xffb21e), (0xe0115f, 0xff8fab), (0xffffff, 0x6e6e6e));
        assert_eq!(tints(colr("Voxel"), ember.0, ember.1).unwrap(), [0xffa785, 0xff552d, 0xff8767, 0xff8363, 0xffa785, 0xffc4a6, 0xffa785, 0xffc4a6, 0xffe5d5, 0xffffff]);
        assert_eq!(tints(colr("Glaze"), ruby.0, ruby.1).unwrap(), [0x812a40, 0x3b171e, 0xd33061, 0xfe3073, 0xf63972, 0xc57f8b, 0xff0078, 0xff4780, 0xc57f8b]);
        assert_eq!(tints(colr("Glaze"), mono.0, mono.1).unwrap(), [0x4e4e4e, 0x242424, 0x7a7a7a, 0x919191, 0x8e8e8e, 0x969696, 0xa0a0a0, 0x9e9e9e, 0x969696]);
        assert_eq!(tints(colr("Hype"), ruby.0, ruby.1).unwrap(), [ruby.0, ruby.1]);
        assert!(tints(colr("Foil"), ruby.0, ruby.1).is_none() && tints(colr("Poster"), ruby.0, ruby.1).is_none());
        // (each palette as long as the face's own first one; written in, every colour opaque, the rest of the file as it was)
        for (face, pr) in [("Nabla-400-latin.woff2", "Voxel"), ("KalniaGlaze-700-latin.woff2", "Glaze"), ("BungeeSpice-400-latin.woff2", "Hype")] {
            let ttf = woff2(file(face).unwrap()).unwrap();
            let cols = tints(colr(pr), ruby.0, ruby.1).unwrap();
            let out = recolour(&ttf, &cols).unwrap();
            assert_eq!(out.len(), ttf.len());
            let cpal = skrifa::FontRef::new(&out).unwrap().cpal().unwrap();
            assert_eq!(cpal.num_palette_entries() as usize, cols.len(), "{face}");
            let (first, recs) = (cpal.color_record_indices()[0].get() as usize, cpal.color_records_array().unwrap().unwrap());
            for (i, c) in cols.iter().enumerate() {
                let r = recs[first + i];
                assert_eq!([r.red, r.green, r.blue, r.alpha], [(c >> 16) as u8, (c >> 8) as u8, *c as u8, 255], "{face} {i}");
            }
        }
        // (a face with no palette: none)
        assert!(recolour(&woff2(file("Anton-400-latin.woff2").unwrap()).unwrap(), &[0xff0000]).is_none());
    }

    // the ghost words' letters: an O is two lines (round it, round its hole), an I one, each in the letter's box; a letter
    // the poster face hasn't, none
    #[test]
    fn poster_letters_as_lines() {
        let at = eframe::egui::pos2(0., 100.);
        let o = super::letter('O', 100., at).unwrap();
        assert_eq!(o.len(), 2);
        assert!(o.iter().all(|l| l.len() > 12 && l.iter().all(|q| (0. ..80.).contains(&q.x) && (0. ..103.).contains(&q.y))), "{o:?}");
        assert_eq!(super::letter('I', 100., at).unwrap().len(), 1);
        assert!(super::letter('\u{4f60}', 100., at).is_none());
    }

    // the user's face: the file for each weight asked, as a browser picks; the italic file for italics
    #[test]
    fn the_users_face_picks_its_weights() {
        let var = Own { lo: 1., hi: 1000., italic: false };
        let ital = Own { italic: true, ..var };
        assert_eq!((own_pick(&[var, ital], 300., false), own_pick(&[var, ital], 700., true), own_pick(&[ital], 400., false)), (0, 1, 0));
        let s = |w: f32| Own { lo: w, hi: w, italic: false };
        let set = [s(300.), s(400.), s(700.)];
        assert_eq!([350., 450., 600., 950., 100., 400.].map(|w| own_pick(&set, w, false)), [0, 1, 2, 2, 0, 1]);
        assert_eq!(own_pick(&[s(300.), s(500.), s(600.)], 450., false), 1); // (between 400 and 500: the heavier up to 500 first)
    }

    // a face's own 😀 taken out of it (the emoji font draws it), its ♥ and letters kept
    #[test]
    fn a_face_s_emoji_go_to_the_emoji_font() {
        let groups: [(u32, u32, u32); 3] = [(0x41, 0x5A, 1), (0x2665, 0x2665, 50), (0x1F600, 0x1F600, 99)];
        let mut b = vec![0u8, 1, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0];
        b.extend(b"cmap".iter().chain(&[0; 4]).chain(&28u32.to_be_bytes()).chain(&64u32.to_be_bytes()));
        b.extend([0, 0, 0, 1, 0, 3, 0, 10, 0, 0, 0, 12, 0, 12, 0, 0, 0, 0, 0, 52, 0, 0, 0, 0, 0, 0, 0, 3]);
        for (a, z, g) in groups {
            b.extend(a.to_be_bytes().iter().chain(&z.to_be_bytes()).chain(&g.to_be_bytes()));
        }
        no_emoji(&mut b);
        let glyph = |k: usize| u32::from_be_bytes(b[56 + 12 * k + 8..56 + 12 * k + 12].try_into().unwrap());
        assert_eq!((glyph(0), glyph(1), glyph(2)), (1, 50, 0));
    }

    // The user's own emoji font: kept in the emoji folder (once; another of its name: a free name), read back; refused
    // only when it isn't a font or would draw every emoji blank (SVG alone, no shapes) — a plain face is theirs to pick
    #[test]
    fn emoji_fonts_kept_named_and_refused() {
        let dir = std::env::temp_dir().join(format!("nf-emoji-fonts-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let tests = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
        let kept = dir.join("emoji");
        let v = emoji_add(&kept, &tests.join("emoji-test.ttf")).unwrap();
        assert_eq!(v, "own:emoji-test.ttf");
        assert_eq!(emoji_add(&kept, &tests.join("emoji-test.ttf")).unwrap(), v, "the same file: kept once");
        let other = dir.join("other");
        std::fs::create_dir_all(&other).unwrap();
        let mut b = std::fs::read(tests.join("emoji-test.ttf")).unwrap();
        b.extend([0; 4]); // (another file, the same font)
        std::fs::write(other.join("emoji-test.ttf"), &b).unwrap();
        assert_eq!(emoji_add(&kept, &other.join("emoji-test.ttf")).unwrap(), "own:emoji-test 2.ttf", "another of its name: a free name");
        b.extend([0; 4]);
        std::fs::write(other.join("emoji-test.otf"), &b).unwrap();
        assert_eq!(emoji_add(&kept, &other.join("emoji-test.otf")).unwrap(), "own:emoji-test 3.otf", "the same name, another kind: a free name (the row shows names alone)");
        std::fs::write(other.join("The app's own.ttf"), &b).unwrap();
        assert_eq!(emoji_add(&kept, &other.join("The app's own.ttf")).unwrap(), "own:The app's own 2.ttf", "the row's own words: a free name");
        let face = emoji_open(&kept.join(emoji_name(&v).unwrap())).unwrap();
        assert!(skrifa::FontRef::new(face.bytes()).is_ok(), "read back");
        std::fs::write(other.join("notes.ttf"), b"hello").unwrap();
        assert_eq!(emoji_add(&kept, &other.join("notes.ttf")).unwrap_err(), "That file isn't a font");
        assert_eq!(emoji_add(&kept, &win_like(&dir).join("arial.ttf")).unwrap(), "own:arial.ttf", "a plain face: theirs to pick");
        assert_eq!(emoji_add(&kept, &tests.join("emoji-test-svg.ttf")).unwrap_err(), "This emoji font draws its pictures in a way the app can't show yet");
        if win_fonts().join("seguiemj.ttf").exists() {
            assert!(emoji_open(&win_fonts().join("seguiemj.ttf")).is_ok(), "COLR: egui draws it");
        }
        let names: Vec<_> = std::fs::read_dir(&kept).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        assert_eq!(names.len(), 5, "refused: nothing kept ({names:?})");
        for v in ["own:../x.ttf", "own:C:x.ttf", "own:", "x.ttf", "own:a/b.ttf"] {
            assert!(emoji_name(v).is_none(), "{v}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    // (the user's own fonts where this computer has them — never the app's, so skipped elsewhere: NETHERFLOW_OWN_FONTS
    // set to a folder as a profile's fonts folder is, emoji.ttf and ui-*.ttf in it)
    #[test]
    fn the_users_own_fonts_are_read() {
        use skrifa::MetadataProvider;
        let Some(dir) = std::env::var_os("NETHERFLOW_OWN_FONTS").map(std::path::PathBuf::from).filter(|d| d.join("emoji.ttf").exists()) else { return };
        assert!(read_emoji(&dir).is_some());
        let ui = read_ui(&dir);
        let files: Vec<Own> = ui.iter().map(|o| o.2).collect();
        assert!(files.iter().any(|f| f.italic) && files.iter().any(|f| !f.italic && f.lo <= 200. && f.hi >= 800.), "{files:?}");
        for (name, data, _) in &ui {
            let cm = skrifa::FontRef::new(data.bytes()).unwrap().charmap();
            let has = |c: char| cm.map(c).is_some_and(|g| g != skrifa::GlyphId::NOTDEF);
            assert!(!has('\u{1F600}') && has('\u{A9}') && has('a'), "{name}");
        }
    }
}
