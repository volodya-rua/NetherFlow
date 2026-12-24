// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// The emoji (the page's): Microsoft's Fluent Emoji (3D, 256 px, MIT: assets/emoji/LICENSE.txt), named by their code
// points (emoji/<code points>.webp) — an emoji in the lyrics, and a word with an emoji of its own ("fire", "dil",
// "moon", "rocket"…), pops it up by the word as it's sung. With the user's own emoji font (fonts.rs), its pictures.
use super::gpu::{EMO_PER, EMO_SLOT};
use super::lay::{Geo, K, O, O0};
use super::looks::{c01, e_back, each};
use super::{Look, Rows, Shot};
use std::collections::HashMap;
use std::f32::consts::PI;
use std::sync::{Arc, Mutex, OnceLock};

/// An emoji's file name: its code points in hex, the variation selector left out (the page's emojiCode).
pub fn code(g: &str) -> String {
    g.chars().filter(|&c| c != '\u{fe0f}').map(|c| format!("{:x}", c as u32)).collect::<Vec<_>>().join("-")
}

// (Extended_Pictographic, near enough: the emoji blocks and the older signs drawn as emoji)
fn pictographic(c: char) -> bool {
    matches!(c as u32, 0x1F000..=0x1FAFF | 0x2600..=0x27BF | 0x2300..=0x23FF | 0x2B00..=0x2BFF | 0x2190..=0x21FF
        | 0x3030 | 0x303D | 0x3297 | 0x3299 | 0xA9 | 0xAE | 0x203C | 0x2049 | 0x2122 | 0x2139 | 0x24C2 | 0x25AA..=0x25FE | 0x2934 | 0x2935)
}

/// The first emoji in a word (its code) and the word without any (a joiner inside a word — Sinhala's — stays).
pub fn split(w: &str) -> (Option<String>, String) {
    let cs: Vec<char> = w.chars().collect();
    let (mut first, mut rest, mut i) = (None, String::new(), 0);
    while i < cs.len() {
        if pictographic(cs[i]) {
            let s = i;
            i += 1;
            while i < cs.len() && (cs[i] == '\u{fe0f}' || (cs[i] == '\u{200d}' && i + 1 < cs.len() && pictographic(cs[i + 1]))) {
                i += if cs[i] == '\u{200d}' { 2 } else { 1 };
            }
            if first.is_none() {
                first = Some(code(&cs[s..i].iter().collect::<String>()));
            }
        } else {
            if cs[i] != '\u{fe0f}' {
                rest.push(cs[i]);
            }
            i += 1;
        }
    }
    (first, rest)
}

// a word's own emoji (English, and the commonest Hindi and Punjabi words in Latin letters) — before any emoji's own name
const WORDS: &[(&str, &str)] = &[
    ("❤️", "love loved loving lover heart hearts dil pyaar pyar ishq mohabbat"), ("💔", "heartbreak heartbroken broken"), ("🔥", "fire burn burning flame flames lit hot aag"),
    ("😭", "cry crying cried tears tear aansu rona"), ("🌙", "moon moonlight chand chaand"), ("⭐", "star stars starlight sitare taare tare"), ("✨", "glitter sparkle sparkles shine shining shiny"),
    ("☀️", "sun sunshine suraj"), ("🌧️", "rain raining baarish barish"), ("🌃", "night midnight tonight raat"), ("💃", "dance dancing dancer nachna"), ("💋", "kiss kisses kissing"),
    ("💎", "diamond diamonds"), ("👑", "king queen crown royalty"), ("😇", "angel angels"), ("😈", "devil demon demons"), ("🌹", "rose roses"), ("🌊", "ocean sea waves wave"),
    ("☁️", "sky clouds cloud heaven"), ("💫", "dream dreams dreaming sapna sapne"), ("📞", "phone call calling"), ("🏎️", "drive driving ride riding car"), ("✈️", "fly flying plane"),
    ("🚀", "rocket space"), ("🌍", "world earth duniya"), ("🎶", "music song songs sing singing melody"), ("🎉", "party celebrate"), ("🍾", "champagne"), ("🍷", "wine drunk drink drinking"),
    ("⏳", "time forever waqt"), ("🥶", "cold ice freezing frozen"), ("👻", "ghost ghosts"), ("💀", "dead die dying death"), ("🙏", "pray prayer god rabb"), ("👀", "eyes look looking aankhein nazar"),
    ("😊", "smile smiling happy khushi"), ("🤯", "crazy insane mind"), ("😔", "sad lonely alone tanha"), ("🦋", "butterfly butterflies"), ("🌸", "flower flowers blossom phool"),
    ("⚡", "lightning thunder electric"), ("💥", "boom bang explode"), ("❄️", "snow winter"), ("💍", "ring marry wedding"), ("🎁", "gift present"), ("🔒", "lock locked"), ("🔑", "key keys"),
    ("🌈", "rainbow"), ("🌌", "galaxy universe"), ("👽", "alien aliens"), ("🏠", "home house ghar"), ("💸", "money cash rich paisa"), ("💰", "gold"), ("🐍", "snake snakes"), ("🐺", "wolf wolves"),
    ("🦁", "lion sher"), ("🧠", "brain"), ("🔮", "magic"), ("🌠", "wish"), ("🎆", "fireworks"), ("🕊️", "peace"), ("⛓️", "chains"), ("🍀", "luck lucky"), ("💤", "sleep sleeping"), ("🌑", "dark darkness"),
    ("🎤", "mic microphone"), ("🎸", "guitar"), ("🥁", "drum drums"), ("🏆", "win winner champion"), ("🌴", "paradise island"), ("🍒", "cherry"), ("🍓", "strawberry"), ("🌶️", "spicy"),
    ("🍫", "chocolate"), ("🍬", "sugar sweet candy"), ("🐝", "honey"), ("🌋", "volcano"), ("🌪️", "storm tornado"), ("🚗", "cars"), ("🏁", "race racing"), ("📸", "camera photo picture"),
    ("🎮", "game games"), ("🃏", "joker"), ("🎲", "dice"), ("🗡️", "knife"), ("🛡️", "shield"), ("🧊", "iced"), ("🌅", "sunrise sunset morning"), ("🌆", "city"), ("🏙️", "skyline"), ("🌺", "tropical"),
    ("😴", "tired"), ("🤑", "paid"), ("😎", "cool"), ("😍", "beautiful gorgeous"), ("🥺", "please"), ("😘", "baby babe"), ("🤝", "deal"), ("💪", "strong strength"), ("🫶", "loveyou"),
];

// the words of the emoji's own names (index.json's: "anchor", "avocado"…), after the words above
fn names() -> &'static HashMap<String, String> {
    static N: OnceLock<HashMap<String, String>> = OnceLock::new();
    N.get_or_init(|| {
        let j: serde_json::Value = serde_json::from_str(include_str!("../../assets/emoji/index.json")).unwrap_or_default();
        serde_json::from_value(j["words"].clone()).unwrap_or_default()
    })
}

/// A word's own emoji, by its letters alone (the page's emojiFor, but for whether there's a picture of it: has).
pub fn word(t: &str) -> Option<String> {
    let w: String = t.to_lowercase().chars().filter(|c| c.is_alphabetic()).collect();
    WORDS.iter().find(|(_, ws)| ws.split(' ').any(|x| x == w)).map(|(g, _)| code(g)).or_else(|| names().get(&w).cloned())
}

/// An emoji's picture, as its file is (WebP).
#[cfg(any(windows, target_os = "android"))]
fn file(code: &str) -> Option<&'static [u8]> {
    let f = super::emoji_files::FILES;
    f.binary_search_by(|x| x.0.cmp(code)).ok().map(|k| f[k].1)
}
// ponytail: no WebP reader but Windows' own here (the image crate's isn't in the cache): no emoji elsewhere yet
#[cfg(not(any(windows, target_os = "android")))]
fn file(_: &str) -> Option<&'static [u8]> {
    None
}

/// Whether there's a picture of an emoji (the page's emoji.codes).
pub fn has(code: &str) -> bool {
    source(code).is_some()
}

// Where an emoji's picture comes from: the user's own emoji font (its glyph there — fonts.rs) over the app's file
enum Src {
    Own(eframe::egui::FontData, u32),
    File(&'static [u8]),
}

fn source(code: &str) -> Option<Src> {
    let own = crate::fonts::own_emoji().and_then(|f| Some(Src::Own(f.clone(), glyph(&f, code)?)));
    own.or_else(|| file(code).map(Src::File))
}

impl Src {
    fn read(self) -> Option<Vec<u8>> {
        match self {
            Src::Own(f, g) => picture(&f, g),
            Src::File(b) => decode(b),
        }
    }
}

// An emoji's glyph in a colour font, by its code: its letters shaped as one glyph (a sequence the font joins — a flag, a
// family, a skin tone), tried again with the variation selector its code leaves out (❤️‍🔥). Each code shaped once.
fn glyph(f: &eframe::egui::FontData, code: &str) -> Option<u32> {
    static SEEN: OnceLock<Mutex<HashMap<String, Option<u32>>>> = OnceLock::new();
    let key = format!("{} {code}", crate::fonts::emoji_gen()); // (each emoji font's own)
    if let Some(g) = SEEN.get_or_init(Default::default).lock().unwrap().get(&key) {
        return *g;
    }
    let cs: Vec<char> = code.split('-').filter_map(|h| char::from_u32(u32::from_str_radix(h, 16).ok()?)).collect();
    let text = |c: char| pictographic(c) && !eframe::epaint::text::has_emoji_presentation(c.encode_utf8(&mut [0; 4]));
    let full: String = cs.iter().flat_map(|&c| [Some(c), text(c).then_some('\u{fe0f}')]).flatten().collect();
    let g = [cs.iter().collect::<String>(), full].iter().find_map(|t| shaped(f, t));
    SEEN.get_or_init(Default::default).lock().unwrap().insert(key, g);
    g
}

// (words shaped in a face as egui shapes them: their one glyph, if it is one and the face has a picture of it)
fn shaped(f: &eframe::egui::FontData, t: &str) -> Option<u32> {
    use skrifa::MetadataProvider;
    let font = skrifa::FontRef::from_index(f.bytes(), f.index).ok()?;
    let data = harfrust::ShaperData::new(&font);
    let mut buf = harfrust::UnicodeBuffer::new();
    buf.push_str(t);
    buf.guess_segment_properties();
    buf.set_flags(harfrust::BufferFlags::REMOVE_DEFAULT_IGNORABLES); // (a joiner or selector left over: gone, not a glyph)
    let gb = data.shaper(&font).build().shape(buf, harfrust::ShapeOptions::new());
    let [g] = gb.glyph_infos() else { return None };
    let gid = skrifa::GlyphId::new(g.glyph_id);
    (g.glyph_id != 0 && font.bitmap_strikes().glyph_for_size(skrifa::instance::Size::unscaled(), gid).is_some()).then_some(g.glyph_id)
}

// An emoji's picture from a colour font, as the slots take it: its biggest (Apple's: 96 px), made 256 x 256 — kept
// whole and in the middle —, premultiplied
fn picture(f: &eframe::egui::FontData, g: u32) -> Option<Vec<u8>> {
    use skrifa::MetadataProvider;
    let font = skrifa::FontRef::from_index(f.bytes(), f.index).ok()?;
    let bm = font.bitmap_strikes().glyph_for_size(skrifa::instance::Size::unscaled(), skrifa::GlyphId::new(g))?;
    let skrifa::bitmap::BitmapData::Png(png) = bm.data else { return None }; // ponytail: PNG pictures alone (CBDT's and sbix' usual kind)
    let mut img = image::load_from_memory_with_format(png, image::ImageFormat::Png).ok()?.into_rgba8();
    for p in img.pixels_mut() {
        let a = p[3] as u32;
        for c in 0..3 {
            p[c] = (p[c] as u32 * a / 255) as u8;
        }
    }
    let k = EMO_SLOT as f32 / img.width().max(img.height()).max(1) as f32;
    let (w, h) = (((img.width() as f32 * k).round() as u32).clamp(1, EMO_SLOT), ((img.height() as f32 * k).round() as u32).clamp(1, EMO_SLOT));
    let img = image::imageops::resize(&img, w, h, image::imageops::FilterType::CatmullRom);
    let (ox, oy) = ((EMO_SLOT - w) / 2, (EMO_SLOT - h) / 2);
    let mut px = vec![0u8; (EMO_SLOT * EMO_SLOT * 4) as usize];
    for (x, y, p) in img.enumerate_pixels() {
        let i = (((oy + y) * EMO_SLOT + ox + x) * 4) as usize;
        px[i..i + 4].copy_from_slice(&[p[0].min(p[3]), p[1].min(p[3]), p[2].min(p[3]), p[3]]); // (no colour past its cover, as the filter can leave)
    }
    Some(px)
}

// An emoji's picture as the graphics card takes it: 256 x 256, RGBA, premultiplied (Windows' own reader, WIC).
#[cfg(windows)]
fn decode(b: &'static [u8]) -> Option<Vec<u8>> {
    use windows::Win32::Graphics::Imaging::*;
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};
    unsafe {
        let com = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
        let px = (|| -> windows::core::Result<Vec<u8>> {
            let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
            let st = wic.CreateStream()?;
            st.InitializeFromMemory(b)?;
            let dec = wic.CreateDecoderFromStream(&st, std::ptr::null(), WICDecodeMetadataCacheOnDemand)?;
            let cv = wic.CreateFormatConverter()?;
            cv.Initialize(&dec.GetFrame(0)?, &GUID_WICPixelFormat32bppPRGBA, WICBitmapDitherTypeNone, None, 0., WICBitmapPaletteTypeMedianCut)?;
            let (mut w, mut h) = (0, 0);
            cv.GetSize(&mut w, &mut h)?;
            let mut px = vec![0u8; (w * h * 4) as usize];
            cv.CopyPixels(std::ptr::null(), w * 4, &mut px)?;
            Ok(if (w, h) == (EMO_SLOT, EMO_SLOT) { px } else { Vec::new() })
        })();
        if com {
            CoUninitialize();
        }
        px.ok().filter(|p| !p.is_empty())
    }
}
#[cfg(target_os = "android")] // (Android's own reader: android.rs)
fn decode(b: &'static [u8]) -> Option<Vec<u8>> {
    crate::android::picture(b, true).filter(|p| (p.0, p.1) == (EMO_SLOT, EMO_SLOT)).map(|p| p.2)
}
#[cfg(not(any(windows, target_os = "android")))]
fn decode(_: &'static [u8]) -> Option<Vec<u8>> {
    None
}

/// The emoji on the graphics card (the page's kinEmoji): 64 slots of 256 px, each one emoji. One asked for and not
/// there takes a free slot — or the one used longest ago, if that's been unused 1.5 s — and comes in a moment later (read
/// on a thread of its own); till then, none. (One that can't be read keeps its slot, never asked again: 64 at most.)
#[derive(Default)]
pub struct Slots {
    at: Vec<Slot>,
    came: Arc<Mutex<Vec<(String, Vec<u8>)>>>,
    font: u32, // (the emoji font's change it was filled for: fonts::emoji_gen)
}

struct Slot {
    code: String,
    used: f64,
    ready: bool,
}

// (a slot's place in the emoji's texture, a pixel in from its edges)
fn uv(k: usize) -> [f32; 4] {
    let (s, a) = (EMO_SLOT as f32, (EMO_SLOT * EMO_PER) as f32);
    let (x, y) = ((k as u32 % EMO_PER) as f32 * s, (k as u32 / EMO_PER) as f32 * s);
    [(x + 1.) / a, (y + 1.) / a, (x + s - 1.) / a, (y + s - 1.) / a]
}

impl Slots {
    /// An emoji's place on the graphics card (now: the clock, ms), once it's there.
    pub fn get(&mut self, code: &str, now: f64) -> Option<[f32; 4]> {
        if self.font != crate::fonts::emoji_gen() {
            // (another emoji font chosen: every slot read again from it, any still being read from the old one dropped)
            self.font = crate::fonts::emoji_gen();
            self.at.clear();
            self.came = Default::default();
        }
        if let Some(k) = self.at.iter().position(|s| s.code == code) {
            self.at[k].used = now;
            return self.at[k].ready.then(|| uv(k));
        }
        let src = source(code)?;
        let k = if self.at.len() < (EMO_PER * EMO_PER) as usize {
            self.at.push(Slot { code: String::new(), used: now, ready: false });
            self.at.len() - 1
        } else {
            let (k, old) = self.at.iter().enumerate().filter(|x| x.1.ready).min_by(|a, b| a.1.used.total_cmp(&b.1.used))?;
            if now - old.used < 1500. {
                return None;
            }
            k
        };
        self.at[k] = Slot { code: code.to_string(), used: now, ready: false };
        let (came, code) = (self.came.clone(), code.to_string());
        std::thread::spawn(move || {
            if let Some(px) = src.read() {
                came.lock().unwrap().push((code, px));
            }
        });
        None
    }

    /// The emoji read since the last frame, each into its slot: the frame's to send to the graphics card; and their codes.
    pub fn take(&mut self) -> (Vec<(u32, Arc<Vec<u8>>)>, Vec<String>) {
        let came = std::mem::take(&mut *self.came.lock().unwrap());
        let mut out = (Vec::new(), Vec::new());
        for (code, px) in came {
            if let Some(k) = self.at.iter().position(|s| s.code == code && !s.ready) {
                self.at[k].ready = true;
                out.0.push((k as u32, Arc::new(px)));
                out.1.push(code);
            }
        }
        out
    }
}

// the looks that keep to type alone (the page's KIN_NO_EMOJI)
const NO_EMOJI: &[&str] = &["stack", "flap", "decode", "typewriter", "highlighter", "glass", "cinema", "acid", "tactical", "killfeed"];
// (an emoji's group: its own, apart from every word's)
const GE: i64 = 1 << 50;

/// A sung word's emoji, popping up by it (at its top corner when it ends its row; above it when another word follows):
/// squashed flat, then stretched tall, then settling — with a soft light behind it (it reads on any ground), a shadow
/// under it, a gentle 3D tilt, a pulse on the beat (the page's kinReact).
pub fn react(s: &Shot, k: &mut K, slots: &mut Slots, lk: &Look) {
    if NO_EMOJI.contains(&lk.key) || s.em.iter().all(Option::is_none) {
        return;
    }
    let b = s.lay.bx;
    each(s, k, |k, st, w, i| {
        if lk.rows == Rows::One && i as i32 != k.nk {
            return;
        }
        let Some(uv) = s.em.get(i).cloned().flatten().and_then(|c| slots.get(&c, k.now)) else { return };
        let hh = b.y1 - b.y0;
        let (size, a) = ((w.fs * 1.2).max(hh * 0.15).min(hh * 0.3), (st.age - 0.05) / 0.45); // (never too small to read)
        if a <= 0. {
            return;
        }
        let (pop, sq, beat) = (e_back(a), 1. + 0.28 * (a.min(1.) * PI * 2.).sin() * (1. - c01(a)), 1. + k.kick * 0.1);
        let end = s.lay.words.get(i + 1).is_none_or(|nx| nx.ri != w.ri);
        let top = w.y - if w.asc != 0. { w.asc } else { w.fs * 0.5 };
        // (Story text's end word sits on a box: the emoji clear of its letters)
        let x = if end { w.x + w.w / 2. + size * if lk.key == "story" { 0.55 } else { 0.25 } } else { w.x };
        let y = if end { top - size * 0.05 } else { top - size * 0.42 } + (k.now / 420. + i as f64).sin() as f32 * size * 0.05;
        let (rz, ry) = ((k.now / 700. + i as f64 * 2.).sin() as f32 * 0.12 + (1. - c01(a)) * 0.6, (k.now / 900. + i as f64).sin() as f32 * 0.25);
        let o = O { s: pop * beat, sx: 1. / sq, sy: sq, rz, ry, wear: Some(0.), g: GE + i as i64, ..O0 };
        let geo = Geo { w: size, h: size, uv, ax: 0. };
        k.card_of(geo, x, y, O { s: o.s * 1.14, mode: 6., blur: 0.5, fill: Some([1., 0.97, 0.9]), a: 0.55, ..o });
        k.card_of(geo, x + size * 0.07, y + size * 0.12, O { mode: 6., blur: 0.35, fill: Some([0.; 3]), a: 0.5, ..o });
        k.card_of(geo, x, y, O { mode: 4., ..o });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_word_s_emoji_and_the_emoji_in_a_word() {
        assert_eq!((code("❤️"), code("🔥"), code("🏳️‍🌈")), ("2764".to_string(), "1f525".to_string(), "1f3f3-200d-1f308".to_string()));
        assert_eq!(split("fire🔥🔥!"), (Some("1f525".into()), "fire!".into()));
        assert_eq!(split("hello"), (None, "hello".into()));
        assert_eq!((word("Fire!"), word("DIL"), word("table")), (Some("1f525".into()), Some("2764".into()), None));
        assert_eq!((word("anchor"), word("Morning")), (Some("2693".into()), Some("1f305".into()))); // (an emoji's own name; the words above first)
    }

    #[cfg(windows)]
    #[test]
    fn an_emoji_is_read_and_comes_into_its_slot() {
        assert!(has("1f525") && has("2764") && !has("23-20e3"));
        let px = decode(file("1f525").unwrap()).expect("Windows reads the WebP");
        assert_eq!(px.len(), 256 * 256 * 4);
        assert!(px.chunks(4).any(|p| p[3] == 255) && px.chunks(4).all(|p| p[0] <= p[3] && p[1] <= p[3] && p[2] <= p[3])); // (premultiplied)
        let mut s = Slots::default();
        assert_eq!((s.get("1f525", 0.), s.get("zzz", 0.)), (None, None));
        let mut came = (Vec::new(), Vec::new());
        for _ in 0..300 {
            came = s.take();
            if !came.0.is_empty() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert_eq!((came.0.len(), came.0[0].0, came.1), (1, 0, vec!["1f525".to_string()]));
        assert_eq!(s.get("1f525", 5.), Some(uv(0)));
        assert_eq!(uv(9), [257. / 2048., 257. / 2048., 511. / 2048., 511. / 2048.]);
    }

    // the user's emoji font (where this computer has it: NETHERFLOW_OWN_FONTS, a profile's fonts folder — fonts.rs'
    // test): an emoji, a sequence it joins (a skin tone, a flag, a family's joiner, one with its selector left out of
    // its code) each one glyph of it, two emoji not; a picture as the slots take it
    #[test]
    fn the_users_emoji_font_gives_the_pictures() {
        let Some(path) = std::env::var_os("NETHERFLOW_OWN_FONTS").map(|d| std::path::PathBuf::from(d).join("emoji.ttf")).filter(|p| p.exists()) else { return };
        let f: &'static eframe::egui::FontData = Box::leak(Box::new(eframe::egui::FontData::from_owned(std::fs::read(path).unwrap())));
        let t0 = std::time::Instant::now();
        for c in ["1f525", "2764", "1f44d-1f3fd", "1f1ee-1f1f3", "1f3f3-200d-1f308", "2764-200d-1f525", "1f468-200d-1f469-200d-1f467"] {
            assert!(glyph(f, c).is_some(), "{c}");
        }
        assert_eq!(glyph(f, "1f600-1f600"), None);
        eprintln!("shaped in {:?}", t0.elapsed());
        let px = picture(f, glyph(f, "1f525").unwrap()).unwrap();
        assert_eq!(px.len(), 256 * 256 * 4);
        assert!(px.chunks(4).any(|p| p[3] == 255) && px.chunks(4).all(|p| p[0] <= p[3] && p[1] <= p[3] && p[2] <= p[3])); // (premultiplied)
        assert_eq!(&px[..4], &[0; 4]); // (its corner clear)
    }
}
