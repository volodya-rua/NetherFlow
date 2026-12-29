// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// Song Wall, the background of the songs you played (the user's word and picture, 22 Dec: "a ton more in the background
// ... they show the other songs the user listened"): the whole window covered by tilted cards, each a song — the ones
// played, newest first, then liked songs and playlists' —, its cover, its name and artist, a timeline and buttons, in
// the app's own faces and icons. Each card is drawn once, on a thread, into one picture (a slot W x H each, COLS a row;
// red: its name and buttons, green: its artist and line, blue: a cover not come yet, alpha: the cover, premultiplied; a
// slot's top left texel: whether its cover or its song is new in this picture; the last row: which slot each song in
// order is in); the scene (wgsl/scenes-wall.wgsl) lays them out, moves them and colours them in the mood's colours.
use crate::extreme::raster::{Fnt, Fonts, Kf, MONO};
use crate::{gfx, icons, model::Track};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex};

pub const NAME: &str = "Song Wall";
const W: usize = 288; // (a card's slot: the scene's SLOT)
const H: usize = 400;
const COLS: usize = 6;
const MOST: usize = 24;
const CS: u32 = 256; // (its cover: at 16, 16, CS across — the scene's COVER)
// (its name in the player's own face, Instrument Serif's italic; its artist in the small capitals, Martian Mono)
static TITLE: Kf = Kf { files: &["InstrumentSerif-400i-latin.woff2", "InstrumentSerif-400i-latin-ext.woff2"], wght: 0., opsz: 0. };

/// A card's song as drawn: its id, name, artist, and where its cover is.
#[derive(Clone, PartialEq)]
struct Song {
    id: String,
    title: String,
    artist: String,
    t: Track,
}

#[derive(Default)]
struct State {
    slots: Vec<Option<String>>,       // (each slot's song: a song keeps its slot while it's on the wall)
    asked: u64,                       // (the print of what was asked to be drawn last)
    shown: Vec<Option<String>>,       // (the picture's own slots)
    pic: Option<Arc<gfx::Pic>>,
    came: f64,                        // (when it came: its newest covers and songs fade in from then)
    hero: Option<(String, f64)>,      // (the song playing's card: its song, since when it's coming in)
    was: Option<String>,              // (the one before it, under it as it comes)
}
static ST: Mutex<Option<State>> = Mutex::new(None);
// (from the thread: the print it was drawn for, its slots, the picture)
type Got = (u64, Vec<Option<String>>, Arc<gfx::Pic>);
static GOT: Mutex<Option<Got>> = Mutex::new(None);
static BUSY: Mutex<bool> = Mutex::new(false);
static IDS: AtomicU64 = AtomicU64::new((7 << 56) + 1);
/// The last picture the graphics card was given (gfx.rs): ours, once there, is let go here.
pub(crate) static SENT: AtomicU64 = AtomicU64::new(0);
/// The graphics card gone (main.rs, forget): the picture on it was the only one there was, drawn again for the next.
#[cfg(target_os = "android")]
pub fn gone() {
    *ST.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

/// The songs for the wall, in order: the one playing, then those played (newest first), liked songs, playlists' songs —
/// each once, MOST at most.
fn wanted(app: &crate::App) -> Vec<Song> {
    let mut out: Vec<Song> = Vec::new();
    let lists = app.lib.playlists.iter().flat_map(|p| p.tracks.iter());
    for t in app.pl.current.iter().chain(app.lib.recent.iter()).chain(app.lib.liked.iter()).chain(lists) {
        if out.len() >= MOST {
            break;
        }
        if !t.ep.is_empty() || out.iter().any(|s| s.id == t.id) {
            continue;
        }
        out.push(Song { id: t.id.clone(), title: t.title.clone(), artist: t.artist.clone(), t: t.clone() });
    }
    out
}

fn print(songs: &[Song], slots: &[Option<String>]) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    for s in songs {
        (&s.id, &s.title, &s.artist).hash(&mut h);
    }
    slots.hash(&mut h);
    (crate::net::agreed(), crate::screen::rests_over()).hash(&mut h); // (its covers are asked for from then on; those a server's rest kept back, then)
    h.finish()
}

impl crate::App {
    /// A frame of the backdrop while Song Wall is the background (screen.rs): the cards' picture, drawn again on a thread
    /// as the songs change; the song playing's card coming in; how far the newest covers have faded in.
    pub fn wall_frame(&mut self, bg: &str, pic: &mut Option<Arc<gfx::Pic>>, g: &mut gfx::Globals) {
        let mut st = ST.lock().unwrap_or_else(|e| e.into_inner());
        if bg != NAME {
            *st = None; // (left: its picture let go — one the thread left behind too)
            GOT.lock().unwrap_or_else(|e| e.into_inner()).take();
            return;
        }
        let st = st.get_or_insert_with(State::default);
        // (on the card now: only its id and size are needed from here — the same id is never sent again)
        if let Some(p) = st.pic.as_ref().filter(|p| !p.rgba.is_empty() && p.id == SENT.load(Relaxed)) {
            st.pic = Some(Arc::new(gfx::Pic { id: p.id, w: p.w, h: p.h, rgba: Vec::new() }));
        }
        let songs = wanted(self);
        // (a song keeps its slot; a new one takes a free one)
        let mut slots: Vec<Option<String>> = st.slots.iter().map(|s| s.clone().filter(|id| songs.iter().any(|x| &x.id == id))).collect();
        for s in &songs {
            if !slots.iter().any(|x| x.as_deref() == Some(s.id.as_str())) {
                match slots.iter().position(|x| x.is_none()) {
                    Some(i) => slots[i] = Some(s.id.clone()),
                    None => slots.push(Some(s.id.clone())),
                }
            }
        }
        while slots.len() > songs.len().max(1) && slots.last().is_some_and(|x| x.is_none()) {
            slots.pop();
        }
        st.slots = slots.clone();
        let key = print(&songs, &slots);
        if let Some((k, s, p)) = GOT.lock().unwrap_or_else(|e| e.into_inner()).take() {
            (st.shown, st.pic, st.came) = (s, Some(p), self.t);
            if k != key {
                st.asked = 0; // (changed meanwhile: drawn again)
            }
            self.drawn[0][0] = -1.; // (a still backdrop: drawn again with it)
        }
        let mut busy = BUSY.lock().unwrap_or_else(|e| e.into_inner());
        if st.asked != key && !*busy {
            *busy = true;
            st.asked = key;
            let (ctx, was) = (self.ctx.clone(), st.shown.clone());
            std::thread::spawn(move || {
                make(key, songs, slots, was, &ctx);
                *BUSY.lock().unwrap_or_else(|e| e.into_inner()) = false;
                ctx.request_repaint();
            });
        }
        drop(busy);
        // the song playing's card: in front, coming in as it starts (once its card is in the picture)
        let slot_of = |id: &str| st.shown.iter().position(|x| x.as_deref() == Some(id));
        let cur = self.pl.current.as_ref().map(|c| c.id.clone()).filter(|id| slot_of(id).is_some());
        if cur.is_some() && st.hero.as_ref().map(|h| &h.0) != cur.as_ref() {
            st.was = st.hero.take().map(|h| h.0);
            st.hero = cur.clone().map(|id| (id, self.t));
        } else if cur.is_none() {
            st.hero = None;
        }
        let k = st.hero.as_ref().map_or(0., |h| ((self.t - h.1) / 1.4).clamp(0., 1.) as f32);
        let k = if crate::cursor::motion() { 1. - (1. - k).powi(3) } else { 1. };
        let (at, dur) = self.clock();
        let hero = st.hero.as_ref().and_then(|h| slot_of(&h.0)).map_or(-1., |i| i as f32);
        let was = st.was.as_deref().and_then(slot_of).filter(|_| k < 1.).map_or(-1., |i| i as f32);
        let n = match st.shown.iter().filter(|x| x.is_some()).count() {
            0 => BLANK,
            c => c,
        };
        let fade = if crate::cursor::motion() { ((self.t - st.came) / 0.8).clamp(0., 1.) as f32 } else { 1. };
        *pic = st.pic.clone();
        g.pic = pic.is_some() as u8 as f32;
        g.f = [hero, k, if dur > 0. { (at / dur).clamp(0., 1.) as f32 } else { 0. }, n as f32];
        (g.c0[3], g.c1[3]) = (was, fade);
        if !self.bg_beat() {
            g.kick = 0.; // (it swells with the beat only when the Background beat is on, as the cover does)
        }
        if (k < 1. || fade < 1.) && (self.still || self.bgq().still) {
            self.drawn[0][0] = -1.; // (a still backdrop: drawn again while they come in)
        }
    }

    /// The wall's songs in the tests' log: how many, and the first two's names.
    pub fn wall_now(&self) -> String {
        let s = wanted(self);
        let names: Vec<&str> = s.iter().take(2).map(|s| s.title.as_str()).collect();
        format!("{} {}", s.len(), if names.is_empty() { "-".into() } else { names.join(", ") })
    }
}

const BLANK: usize = 6; // (no song yet: plain cards, their art the mood's)

// The picture: every slot's card (its words, buttons and line; a cover not come yet marked), then the covers kept on
// this device, at once; then those asked of the internet, and the picture again with them.
fn make(key: u64, songs: Vec<Song>, slots: Vec<Option<String>>, was: Vec<Option<String>>, ctx: &eframe::egui::Context) {
    let blank = songs.is_empty();
    let n = if blank { BLANK } else { slots.len() };
    let rows = n.div_ceil(COLS);
    let (aw, ah) = (COLS * W, rows * H + 2);
    let mut rgba = vec![0u8; aw * ah * 4];
    let mut fonts = Fonts::default();
    let song = |i: usize| slots.get(i).and_then(|x| x.as_ref()).and_then(|id| songs.iter().find(|s| &s.id == id));
    for i in 0..n {
        let s = song(i);
        if s.is_none() && !blank {
            continue;
        }
        card(&mut rgba, aw, i, s, &mut fonts);
        // (its top left texel: blue — no words; green — a song new to this slot)
        let o = ((i / COLS) * H * aw + (i % COLS) * W) * 4;
        rgba[o + 2] = if blank { 255 } else { 0 };
        rgba[o + 1] = if s.is_some_and(|s| was.get(i).and_then(|x| x.as_ref()) != Some(&s.id)) { 255 } else { 0 };
    }
    // (the last row: the songs in order, each its slot)
    let order: Vec<usize> = if blank { (0..n).collect() } else { songs.iter().filter_map(|s| slots.iter().position(|x| x.as_ref() == Some(&s.id))).collect() };
    for (r, i) in order.iter().enumerate() {
        rgba[((ah - 1) * aw + r) * 4] = *i as u8;
    }
    let send = |rgba: Vec<u8>| {
        let pic = gfx::Pic { id: IDS.fetch_add(1, Relaxed), w: aw as u32, h: ah as u32, rgba };
        *GOT.lock().unwrap_or_else(|e| e.into_inner()) = Some((key, slots.clone(), Arc::new(pic)));
        ctx.request_repaint();
    };
    if blank {
        send(rgba);
        return;
    }
    let mut owed = Vec::new();
    for i in 0..n {
        if let Some(s) = song(i) {
            match cover(&s.t, false) {
                Some(c) => put_cover(&mut rgba, aw, i, &c, false),
                None => owed.push(i),
            }
        }
    }
    if owed.is_empty() {
        send(rgba); // (the picture itself, not a copy of it)
        return;
    }
    send(rgba.clone());
    // (asked of the internet: shown as they come, each fading in from its tile — the slots' green cleared, their songs in already)
    for i in 0..n {
        rgba[((i / COLS) * H * aw + (i % COLS) * W) * 4 + 1] = 0;
    }
    let mut got = false;
    for i in owed {
        if let Some(c) = song(i).and_then(|s| cover(&s.t, true)) {
            put_cover(&mut rgba, aw, i, &c, true);
            got = true;
        }
    }
    if got {
        send(rgba);
    }
}

// (a song's cover: its own on this device, else one kept from the internet — or, `net`, asked of it; its middle square)
fn cover(t: &Track, net: bool) -> Option<image::RgbaImage> {
    let file = || (!t.src.is_empty()).then(|| crate::tags::read(std::path::Path::new(&t.src)).cover).flatten();
    let urls = || {
        let yt = crate::uploads::known_for(t, &[]).unwrap_or_default();
        let mut u = vec![if t.art.is_empty() { String::new() } else { crate::search::art_url(&t.art, 300) }, t.art.clone(), if yt.is_empty() { String::new() } else { format!("https://i.ytimg.com/vi/{yt}/mqdefault.jpg") }];
        let mut seen = std::collections::HashSet::new();
        u.retain(|x| !x.is_empty() && !x.contains(' ') && seen.insert(x.clone()));
        u.join(" ")
    };
    let b = crate::saved::kept_cover(&t.id).or_else(file).or_else(|| {
        let u = urls();
        if u.is_empty() {
            None
        } else if net {
            crate::screen::cover_asked(&u, crate::screen::playing(&t.id)).ok()
        } else {
            crate::screen::cover_kept(&u)
        }
    })?;
    let im = crate::edges::pictures::decode(&b)?;
    let s = im.width().min(im.height()).max(1);
    Some(im.crop_imm((im.width() - s) / 2, (im.height() - s) / 2, s, s).resize_exact(CS, CS, image::imageops::FilterType::Lanczos3).to_rgba8())
}

// (the cover into slot i, round-cornered (10), premultiplied; `fresh`: marked to fade in from its tile)
fn put_cover(rgba: &mut [u8], aw: usize, i: usize, c: &image::RgbaImage, fresh: bool) {
    let (ox, oy) = ((i % COLS) * W + 16, (i / COLS) * H + 16);
    let half = CS as f32 / 2.;
    for y in 0..CS as usize {
        for x in 0..CS as usize {
            let a = 1. - round_box(x as f32 + 0.5 - half, y as f32 + 0.5 - half, half, 10.).clamp(0., 1.);
            let p = c.get_pixel(x as u32, y as u32).0;
            let o = ((oy + y) * aw + ox + x) * 4;
            let k = a * p[3] as f32 / 255.;
            rgba[o..o + 4].copy_from_slice(&[(p[0] as f32 * k).round() as u8, (p[1] as f32 * k).round() as u8, (p[2] as f32 * k).round() as u8, (255. * k).round() as u8]);
        }
    }
    let o = ((i / COLS) * H * aw + (i % COLS) * W) * 4;
    rgba[o] = if fresh { 255 } else { 0 };
}

// (how far outside a rounded square (half side `b`, corners `r`) a point from its middle is, in pixels; under 0 inside)
fn round_box(x: f32, y: f32, b: f32, r: f32) -> f32 {
    let (qx, qy) = (x.abs() - b + r, y.abs() - b + r);
    qx.max(0.).hypot(qy.max(0.)) + qx.max(qy).min(0.) - r + 0.5
}

// One card into slot i: its cover's place marked (blue) till the cover comes, its name (red), its artist in small
// capitals and its timeline's line (green), its buttons (red) and heart (green). None: a plain card, no words.
fn card(rgba: &mut [u8], aw: usize, i: usize, s: Option<&Song>, fonts: &mut Fonts) {
    let (ox, oy) = ((i % COLS) * W, (i / COLS) * H);
    let half = CS as f32 / 2.;
    for y in 0..CS as usize {
        for x in 0..CS as usize {
            let a = 1. - round_box(x as f32 + 0.5 - half, y as f32 + 0.5 - half, half, 10.).clamp(0., 1.);
            rgba[((oy + 16 + y) * aw + ox + 16 + x) * 4 + 2] = (255. * a).round() as u8;
        }
    }
    let Some(s) = s else { return };
    let title = fit(fonts, Fnt::Kf(&TITLE), &s.title, 26., 0., 250.);
    let artist = fit(fonts, Fnt::Kf(&MONO), &(if s.artist.is_empty() { "Unknown artist".into() } else { s.artist.to_uppercase() }), 10.5, 0.12, 250.);
    let mut cx = vello_cpu::RenderContext::new(W as u16, H as u16);
    let mut line = |cx: &mut vello_cpu::RenderContext, f: Fnt, text: &str, fs: f32, ls: f32, x: f64, base: f64| {
        let mut x = x;
        let words: Vec<String> = if ls > 0. { text.chars().map(|c| c.to_string()).collect() } else { vec![text.to_string()] };
        for w in words {
            let r = fonts.run(f, &w, fs);
            cx.set_transform(vello_cpu::kurbo::Affine::translate((x, base)));
            cx.fill_path(&r.path);
            x += (r.adv + ls * fs) as f64;
        }
    };
    cx.set_paint(vello_cpu::color::palette::css::RED);
    line(&mut cx, Fnt::Kf(&TITLE), &title, 26., 0., 18., 306.);
    cx.set_paint(vello_cpu::color::palette::css::LIME);
    line(&mut cx, Fnt::Kf(&MONO), &artist, 10.5, 0.12, 19., 329.);
    // (the timeline's line: the scene draws how far along it is, and its dot)
    cx.set_transform(vello_cpu::kurbo::Affine::IDENTITY);
    cx.fill_rect(&vello_cpu::kurbo::Rect::new(18., 349., 270., 351.));
    cx.flush();
    let mut pm = vello_cpu::Pixmap::new(W as u16, H as u16);
    cx.render(&mut pm, &mut vello_cpu::Resources::new());
    let px = pm.data_as_u8_slice();
    for y in 0..H {
        for x in 0..W {
            let (q, o) = ((y * W + x) * 4, ((oy + y) * aw + ox + x) * 4);
            rgba[o] = rgba[o].max(px[q]);
            rgba[o + 1] = rgba[o + 1].max(px[q + 1]);
        }
    }
    // the buttons, the app's own icons: back, play, next (red), and the heart (green)
    for (ic, size, cx_, ch) in [(&icons::PREV, 18, 108., 0), (&icons::PLAY, 22, 144., 0), (&icons::NEXT, 18, 180., 0), (&icons::LINE_HEART, 18, 260., 1)] {
        let im = icons::draw(ic, size, None);
        let [iw, ih] = im.size;
        let (x0, y0) = ((ox as f32 + cx_ - iw as f32 / 2.).round() as usize, (oy as f32 + 378. - ih as f32 / 2.).round() as usize);
        for y in 0..ih {
            for x in 0..iw {
                let o = ((y0 + y) * aw + x0 + x) * 4 + ch;
                rgba[o] = rgba[o].max(im.pixels[y * iw + x].a());
            }
        }
    }
}

// (words that fit `max` px: cut, with "…", where they don't)
fn fit(fonts: &mut Fonts, f: Fnt, s: &str, fs: f32, ls: f32, max: f32) -> String {
    let wide = |fonts: &mut Fonts, t: &str| fonts.width(f, t, fs) + ls * fs * t.chars().count() as f32;
    if wide(fonts, s) <= max {
        return s.to_string();
    }
    let mut cs: Vec<char> = s.chars().collect();
    while cs.pop().is_some() {
        let t = format!("{}…", cs.iter().collect::<String>().trim_end());
        if wide(fonts, &t) <= max {
            return t;
        }
    }
    String::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    // (the wall fills from what was played, newest first, then liked songs: each once, the playing one first)
    #[test]
    fn fills_from_played() {
        let t = |n: u32| Track { id: format!("s{n}"), title: format!("Song {n}"), artist: "Somebody".into(), dur: 200., ..Default::default() };
        let songs: Vec<Song> = [t(3), t(2), t(1), t(2)].iter().map(|t| Song { id: t.id.clone(), title: t.title.clone(), artist: t.artist.clone(), t: t.clone() }).collect();
        let mut lib = crate::library::Library::default();
        for x in songs.iter().rev() {
            lib.remember(&x.t);
        }
        lib.liked = vec![t(9), t(1)];
        let ids: Vec<String> = lib.recent.iter().chain(lib.liked.iter()).fold(Vec::new(), |mut v: Vec<String>, x| {
            if !v.contains(&x.id) {
                v.push(x.id.clone());
            }
            v
        });
        assert_eq!(ids, ["s3", "s2", "s1", "s9"]);
        // a card drawn: its name in red, its cover's place marked in blue, its buttons there
        let mut rgba = vec![0u8; COLS * W * (H + 2) * 4];
        card(&mut rgba, COLS * W, 0, Some(&songs[0]), &mut Fonts::default());
        let at = |x: usize, y: usize, c: usize| rgba[(y * COLS * W + x) * 4 + c];
        assert_eq!(at(144, 144, 2), 255, "the cover's place");
        assert!((18..200).any(|x| (290..310).any(|y| at(x, y, 0) > 128)), "its name");
        assert!((136..152).any(|x| (370..386).any(|y| at(x, y, 0) > 128)), "its play button");
        assert!(at(100, 350, 1) > 128, "its timeline");
    }
}
