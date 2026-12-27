// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// Library › Import › Scan a QR code (the page's scanQr): a song's, an album's or a playlist's code on Spotify, Apple
// Music or YouTube Music, or one of NetherFlow's own — and nothing else (the user's rule: any other link, or text, is
// said so and not opened). A song plays; an album or a playlist is imported. Read from a picture of the code (a
// screenshot) chosen in Windows' own box, or the PC's camera live in its square (cam.rs) — people/qr.rs reads them,
// nothing kept or sent anywhere. And the look the Import page's dialogs share (the page's .consent): spotify.rs's too.

use super::{ours, read, Act};
use crate::pages::{link, shadow};
use crate::screen::Cx;
use crate::ui::{self, fade, lbl, txt, Fam};
use crate::App;
use eframe::egui::epaint::RectShape;
use eframe::egui::text::{LayoutJob, TextFormat};
use eframe::egui::{self, pos2, vec2, Color32, FontFamily, FontId, Rect, Sense, Stroke, StrokeKind};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// What a press of the scanner's does (Act::Scan).
#[derive(Clone, PartialEq, Debug)]
pub enum Do {
    /// Opened for what it reads (the tests' "scan" — Import's —, "tg:scan", "sync:scan").
    Open(Mode),
    /// Choose a picture: Windows' own box.
    Pick,
    Close,
    /// The next camera, where there are several.
    Next,
    /// A picture of a code chosen (the box's, or the tests' "scanpic:<path>").
    File(PathBuf),
}

/// What it was opened for (the page's scanMode): Import's — the services' links —, Listen together's code (its "Scan the
/// code"), or Sync everywhere's library code (Settings › Sync's "Scan a code").
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Mode {
    #[default]
    Music,
    Together,
    Library,
}

/// What its threads say back.
pub enum Got {
    Picked(Option<PathBuf>),
    /// What the picture's code says ("": no code in it); None: not a picture this computer reads.
    Read(Option<String>),
    /// The camera's (of the scanner's opening it was started for).
    Cam(u64, super::cam::Said),
}

#[derive(Default)]
pub struct Scan {
    pub(super) open: Option<f64>, // (since when)
    note: String,
    picking: bool,
    mode: Mode,
    cam: Option<super::cam::Cam>,
    tex: Option<egui::TextureHandle>,
    gen: u64,     // (which opening's camera)
    which: usize, // (which camera)
    cams: usize,  // (how many, once it shows)
    last: String, // (the code the camera last saw: what it says, said once)
}

// (the tests' "Choose a picture": the picture it's as if chosen in Windows' box — --pick; Windows' box never opens in a test)
static PICK: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
pub fn flag(p: Option<String>) {
    if let Some(p) = p {
        let _ = PICK.set(p.into());
    }
}

// the services whose codes open (the page's SCAN_HOSTS)
const HOSTS: [(&str, &str); 8] = [("listenbrainz.org", "ListenBrainz"), ("audius.co", "Audius"), ("open.spotify.com", "Spotify"), ("spotify.link", "Spotify"), ("spotify.app.link", "Spotify"), ("music.apple.com", "Apple Music"), ("music.youtube.com", "YouTube Music"), ("volodya-rua.github.io", "NetherFlow")];
const NOTE: &str = "No camera here. Choose a picture of the code instead.";
const DENIED: &str = "Camera not allowed. Choose a picture, or allow it in Windows' Settings.";
const FAILED: &str = "Couldn't start the camera. Choose a picture instead.";

// what it says while the camera looks (the page's)
fn point(mode: Mode) -> &'static str {
    match mode {
        Mode::Library => "Point at the code in Settings › Sync on your other device.",
        Mode::Together => "Point at the code on your friend's screen.",
        Mode::Music => "Point the camera at the QR code.",
    }
}
const HINT: &str = "Spotify codes don't scan here: copy the link, paste it in Import.";

/// A code's link if it's one of those services' — https, a spotify:track:… one as its open.spotify.com link — and
/// whose it is (the page's scanLink).
fn scan_link(text: &str) -> Option<(String, &'static str)> {
    let t = text.trim();
    let t = match t.split(':').collect::<Vec<_>>()[..] {
        [s, k, id] if s.eq_ignore_ascii_case("spotify") && ["track", "album", "playlist"].contains(&k.to_ascii_lowercase().as_str()) && !id.is_empty() && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') => {
            format!("https://open.spotify.com/{}/{id}", k.to_ascii_lowercase())
        }
        _ => t.to_string(),
    };
    let low = t.to_ascii_lowercase();
    let rest = &t[["https://", "http://"].iter().find(|s| low.starts_with(**s))?.len()..];
    let host = &rest[..rest.find(['/', '?', '#']).unwrap_or(rest.len())];
    let name = host.split(':').next().unwrap_or("").to_ascii_lowercase();
    let whose = HOSTS.iter().find(|h| h.0 == name).filter(|_| !host.contains('@'))?.1;
    Some((format!("https://{}{}", host.to_ascii_lowercase(), &rest[host.len()..]), whose))
}

/// Sync everywhere's library code, as its QR code says it (the page's LIB_QR: netherflow-library:1/ and its 16).
fn lib_code(text: &str) -> Option<&str> {
    let c = text.trim().strip_prefix("netherflow-library:1/")?;
    (c.len() == 16 && c.bytes().all(|b| b.is_ascii_uppercase() || (b'2'..=b'9').contains(&b))).then_some(c)
}

/// What the code in a picture says ("": none) — the picture made 1600 px across at most (enough for a code, quick to
/// read), its clear parts white; None: not a picture this computer reads.
fn code_in(path: &Path) -> Option<String> {
    super::cam::code_in_at(crate::edges::read_picture(&std::fs::read(path).ok()?)?.into_rgba8(), 1600)
}

// ---------- the dialogs' look (the page's .consent) ----------

/// Words of a dialog in the page's system face (Segoe UI), `size` px on lines `lh` apart, wrapped at `w`; *between
/// stars*, bold.
pub(crate) fn para(ctx: &egui::Context, words: &str, size: f32, lh: f32, col: Color32, w: f32) -> Arc<egui::Galley> {
    let ui_face = ctx.fonts(|f| f.definitions().families.contains_key(&FontFamily::Name("ui".into())));
    let mut job = LayoutJob::default();
    for (i, part) in words.split('*').enumerate() {
        let fam = match (ui_face, i % 2 == 1) {
            (true, true) => FontFamily::Name("ui-b".into()),
            (true, false) => FontFamily::Name("ui".into()),
            _ => FontFamily::Proportional,
        };
        job.append(part, 0., TextFormat { font_id: FontId::new(size, fam), color: col, line_height: Some(lh), ..Default::default() });
    }
    job.wrap.max_width = w;
    ctx.fonts_mut(|f| f.layout_job(job))
}

/// While one of Import's dialogs is open: whether Esc was pressed, to close it.
pub(super) fn keys(ctx: &egui::Context) -> bool {
    ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
}

/// After its buttons have had them: what's left of the keys is no one's behind it (the box under it, the app's own keys).
pub(super) fn keys_done(ctx: &egui::Context) {
    ctx.input_mut(|i| i.events.retain(|e| !matches!(e, egui::Event::Key { .. } | egui::Event::Text(_) | egui::Event::Paste(_))));
}

/// One of Import's dialogs, `content` tall: the window dimmed under it, nothing behind it pressed; its box 560 wide at
/// most in the window's middle (the window less 38 tall at most: past that, it scrolls under the pointer); it fades in,
/// 0.4 s. Its painter (clipped to the box), its box, and where its content begins (28 in, scrolled).
pub(super) fn dialog(ui: &mut egui::Ui, c: &Cx, id: &str, fade_in: f32, content: f32, scroll: &mut f32) -> (egui::Painter, Rect, f32) {
    let (th, w, h) = (c.th, c.w, c.h);
    let mut p = c.p.clone();
    p.multiply_opacity(if crate::cursor::motion() { fade_in.clamp(0., 1.) } else { 1. });
    p.rect_filled(c.s, 0., fade(th.bg, 0.82));
    ui.interact(c.s, egui::Id::unique((id, "behind")), Sense::CLICK | Sense::DRAG);
    let (bw, bh) = ((w - 32.).min(560.), (content + 58.).min(h - 38.));
    let r = Rect::from_min_size(pos2((w - bw) * 0.5, (h - bh) * 0.5), vec2(bw, bh));
    if c.ctx.input(|i| i.pointer.hover_pos()).is_some_and(|at| r.contains(at)) {
        *scroll -= c.ctx.input(|i| i.smooth_scroll_delta.y);
    }
    *scroll = scroll.clamp(0., (content + 58. - bh).max(0.));
    if !crate::themes::look::frost(c, &p, r, 22., 1.) {
        shadow(&p, r, 22., 40., 120., 0.7);
        p.rect_filled(r, 22., th.bg);
        p.rect_stroke(r, 22., Stroke::new(1., th.hair()), StrokeKind::Inside);
    }
    ui.interact(r, egui::Id::unique((id, "box")), Sense::CLICK);
    (p.with_clip_rect(r.shrink(1.).intersect(c.p.clip_rect())), r, r.top() + 29. - *scroll)
}

/// A dialog's buttons at its foot, from the right, 24 apart: its links, then its pill (the last); the one pressed.
pub(super) fn buttons(ui: &mut egui::Ui, c: &Cx, p: &egui::Painter, r: Rect, y: f32, id: &str, words: &[&str]) -> Option<usize> {
    let (th, cy) = (c.th, y + 19.4);
    let last = words.len().saturating_sub(1);
    let widths: Vec<f32> = words.iter().enumerate().map(|(i, w)| if i == last { lbl(w, th.bg).w(500.).width(p) + 40. } else { lbl(w, th.ink).width(p) }).collect(); // (the pill's width: voice.rs)
    let mut hit = None;
    for (i, (w, right)) in words.iter().zip(ui::from_right(&widths, r.right() - 29., 24.)).enumerate() {
        let key = format!("{id}-{i}");
        let pressed = if i == last { crate::voice::pill(ui, p, &th, &key, right, cy, w, false).1 } else { link(ui, p, &key, pos2(right - widths[i], cy), w, th.ink).clicked() };
        if pressed {
            hit = Some(i);
        }
    }
    hit
}

impl App {
    pub(crate) fn scan_do(&mut self, d: Do) {
        match d {
            Do::Open(mode) => {
                self.panel = None; // (the panel it was opened from gives way, as the page's hidePopover)
                let gen = self.bridge.scan.gen + 1;
                self.bridge.scan = Scan { open: Some(self.t), note: point(mode).into(), mode, gen, ..Default::default() };
                self.scan_cam();
            }
            Do::Next => {
                self.bridge.scan.which += 1;
                self.bridge.scan.gen += 1;
                self.scan_cam();
            }
            Do::Close => self.scan_shut(),
            // (Windows' own box, on a thread of its own; never in a test run: off the screen, it would open on it)
            Do::Pick => {
                if let (true, Some(f)) = (self.o.offscreen, PICK.get()) {
                    return self.scan_do(Do::File(f.clone()));
                }
                if self.o.offscreen {
                    return self.say("Scan a QR code: Windows' file box isn't opened in a test");
                }
                if std::mem::replace(&mut self.bridge.scan.picking, true) {
                    return;
                }
                let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
                std::thread::spawn(move || {
                    let f = crate::edges::file_box("Pictures", crate::edges::PICTURES).into_iter().next();
                    let _ = tx.send(crate::Msg::Bridge(super::Msg::Scan(Got::Picked(f))));
                    ctx.request_repaint();
                });
            }
            Do::File(f) => {
                self.bridge.scan.last.clear();
                let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
                std::thread::spawn(move || {
                    let _ = tx.send(crate::Msg::Bridge(super::Msg::Scan(Got::Read(code_in(&f)))));
                    ctx.request_repaint();
                });
            }
        }
    }

    pub(super) fn scan_got(&mut self, g: Got) {
        match g {
            Got::Picked(f) => {
                self.bridge.scan.picking = false;
                if let Some(f) = f {
                    self.scan_do(Do::File(f));
                }
            }
            Got::Cam(g, _) if g != self.bridge.scan.gen || self.bridge.scan.cam.is_none() => {} // (an earlier opening's)
            Got::Cam(_, super::cam::Said::Live(n)) => self.bridge.scan.cams = n,
            Got::Cam(_, super::cam::Said::Seen(t)) => {
                if t != std::mem::replace(&mut self.bridge.scan.last, t.clone()) {
                    self.note(format!("scan camera saw {t}"));
                    self.scan_text(&t);
                }
            }
            Got::Cam(_, super::cam::Said::Gone(why)) => {
                (self.bridge.scan.cam, self.bridge.scan.tex) = (None, None);
                self.scan_say(match why {
                    super::cam::Why::NoCamera => NOTE,
                    super::cam::Why::Denied => DENIED,
                    super::cam::Why::Failed => FAILED,
                });
            }
            Got::Read(None) => self.scan_say("Couldn't read that picture."),
            Got::Read(Some(t)) if t.is_empty() => self.scan_say("No QR code found: try a sharper picture."),
            Got::Read(Some(t)) => self.scan_text(&t),
        }
    }

    // the camera (again) for this opening: in a test, the stand-in's or none
    fn scan_cam(&mut self) {
        let s = &mut self.bridge.scan;
        (s.cam, s.tex, s.last) = (None, None, String::new());
        let (tx, ctx, gen) = (self.tx.clone(), self.ctx.clone(), s.gen);
        s.cam = Some(super::cam::start(s.which, self.o.offscreen, ctx.clone(), move |said| {
            let _ = tx.send(crate::Msg::Bridge(super::Msg::Scan(Got::Cam(gen, said))));
            ctx.request_repaint();
        }));
    }

    // the scanner closed, its camera let go at once
    fn scan_shut(&mut self) {
        let s = &mut self.bridge.scan;
        (s.open, s.cam, s.tex) = (None, None, None);
    }

    fn scan_say(&mut self, m: &str) {
        self.note(format!("scan said {m}"));
        self.bridge.scan.note = m.into();
    }

    // what a code says (the page's scanGot): one of the services' songs plays, an album or a playlist is imported, one of
    // NetherFlow's own opens (a shared list, a song's own, a session joined) — the scanner closed; anything else, said so
    fn scan_text(&mut self, text: &str) {
        // (Sync everywhere's library code, whatever it was opened for: joined, its panel open)
        if let Some(code) = lib_code(text) {
            self.note(format!("scan opened library {code}"));
            self.scan_shut();
            let ctx = self.ctx.clone();
            self.sync_act(&ctx, crate::sync::Act::Panel);
            return self.sync_act(&ctx, crate::sync::Act::Join(code.into()));
        }
        let mode = self.bridge.scan.mode;
        if mode == Mode::Library {
            return self.scan_say("Not a library code. Find it in Settings › Sync.");
        }
        let tg = matches!(crate::people::share::kind(text), Some(crate::people::share::Kind::Together(_)));
        if mode == Mode::Together && !tg {
            return self.scan_say("Not a Listen together code. Your friend's people button shows it.");
        }
        let Some((lk, whose)) = scan_link(text) else {
            let low = text.trim_start().to_ascii_lowercase();
            return self.scan_say(if low.starts_with("http://") || low.starts_with("https://") {
                "Not opened: that isn't a music link NetherFlow knows."
            } else {
                "That code isn't a music link NetherFlow knows."
            });
        };
        let song = read::video_in(&lk).is_some() || read::is_song_link(&lk);
        if !song && !read::is_playlist_link(&lk) && !ours(&lk) {
            return self.scan_say(&format!("That {whose} link isn't a song, album or playlist."));
        }
        self.note(format!("scan opened {lk}"));
        self.scan_shut();
        if song {
            self.bridge_play(lk);
        } else {
            self.bridge_import(&lk, false);
        }
    }

    /// Its line in the tests' log, once it's been opened.
    pub(super) fn scan_log(&self) -> Option<String> {
        let s = &self.bridge.scan;
        (!s.note.is_empty()).then(|| format!("   scan open {} | note {} | for {:?} | camera {}", s.open.is_some(), s.note, s.mode, if s.tex.is_some() { "live" } else if s.cam.is_some() { "on" } else { "off" }))
    }

    /// The scanner over Import, while it's open (drawn last on its page): its kicker and heading, the camera's square —
    /// the camera in it, as a mirror (a computer's faces you, as the page's), or with none its glow alone; the frame
    /// where a code goes over it —, what it says, the hint, Close, Switch camera (where there are several) and Choose a
    /// picture.
    pub(super) fn scan_ui(&mut self, ui: &mut egui::Ui, c: &Cx, acts: &mut Vec<crate::Act>, esc: bool) {
        let Some(since) = self.bridge.scan.open else { return };
        if esc {
            return acts.push(crate::Act::Bridge(Act::Scan(Do::Close)));
        }
        self.about_face(&c.ctx);
        let (ctx, th, w, h) = (c.ctx.clone(), c.th, c.w, c.h);
        let iw = (w - 32.).min(560.) - 58.;
        let (fs, side) = ((0.05 * w).clamp(32., 46.), 440f32.min(iw).min(0.52 * h));
        let kick = lbl("Scan a QR code", th.a).lh(16.8).wrap(iw).galley(&c.p);
        let mode = self.bridge.scan.mode;
        let title = match mode {
            Mode::Library => "Your library code",
            Mode::Together => "The Listen together code",
            Mode::Music => "Spotify, Apple Music, YouTube Music, NetherFlow",
        };
        let head = txt(title, fs, Fam::SerifI, th.ink).lh(fs).wrap(iw).galley(&c.p);
        let note = para(&ctx, &self.bridge.scan.note, 14., 23.8, th.ink(0.76), iw);
        let hint = para(&ctx, HINT, 12.5, 20., fade(th.ink(0.76), 0.55), iw);
        let hint_h = if mode == Mode::Music { 6. + hint.size().y } else { 0. }; // (the hint: Import's alone, as the page's scHint)
        let content = kick.size().y + 10. + head.size().y + 14. + 4. + side + 18. + note.size().y + hint_h + 22. + 38.8;
        let mut scroll = 0.;
        // (over a page or the player it comes in as one layer: smooth.rs — its own fade on Import alone)
        let own = self.page == Some(crate::View::Import);
        let ui = &mut self.kbd_modal(ui, "scan"); // (the page's modal dialog: the keys go in with it, its heading first)
        let (p, r, mut y) = dialog(ui, c, "scan", if own { ((self.t - since) / 0.4) as f32 } else { 1. }, content, &mut scroll);
        let x = r.left() + 29.;
        let (kh, hh) = (kick.size().y, head.size().y);
        p.galley(pos2(x, y), kick, th.a);
        y += kh + 10.;
        ui::heading(ui, "scan-head", Rect::from_min_size(pos2(x, y), head.size()), head.text());
        p.galley(pos2(x, y), head, th.ink);
        y += hh + 14. + 4.;
        // the camera's square: a glow in the mood's colour, a hairline round it, and the frame where a code goes,
        // breathing (2.4 s; still with Windows' animations off)
        let sq = Rect::from_center_size(pos2(r.center().x, y + side * 0.5), vec2(side, side));
        p.add(RectShape::filled(sq.translate(vec2(0., 18.)), 18., fade(th.a, 0.22)).with_blur_width(60.));
        p.rect_filled(sq, 18., th.bg);
        let pq = p.with_clip_rect(sq.intersect(p.clip_rect()));
        for k in 0..16 {
            pq.circle_filled(sq.center(), side * 0.495 * (1. - k as f32 / 16.), fade(th.a, 0.14 / 16.)); // (its radial glow, 14 % at its middle)
        }
        // (the camera's newest frame, filling the square as the page's video does: its middle, mirrored)
        if let Some(im) = self.bridge.scan.cam.as_ref().and_then(|cam| cam.frame.lock().unwrap().take()) {
            match &mut self.bridge.scan.tex {
                Some(t) => t.set(im, egui::TextureOptions::LINEAR),
                t => *t = Some(ctx.load_texture("scan-camera", im, egui::TextureOptions::LINEAR)),
            }
        }
        if let Some(t) = &self.bridge.scan.tex {
            let [tw, th_] = t.size().map(|v| v as f32);
            let (u, v) = (((tw / th_) - 1.).max(0.) / (tw / th_) * 0.5, ((th_ / tw) - 1.).max(0.) / (th_ / tw) * 0.5);
            p.add(RectShape::filled(sq, 18., Color32::WHITE).with_texture(t.id(), Rect::from_min_max(pos2(1. - u, v), pos2(u, 1. - v))));
        }
        p.rect_stroke(sq, 18., Stroke::new(1., th.hair()), StrokeKind::Outside);
        let breath = if crate::cursor::motion() { 0.775 + 0.225 * (self.t * std::f64::consts::TAU / 2.4).cos() as f32 } else { 1. };
        let frame = sq.shrink(side * 0.17);
        for (grow, a) in [(6., 0.10), (3., 0.18)] {
            p.rect_stroke(frame.expand(grow), 16. + grow, Stroke::new(2., fade(th.a, a * breath)), StrokeKind::Middle);
        }
        p.rect_stroke(frame, 16., Stroke::new(2., fade(th.a, breath)), StrokeKind::Middle);
        y += side + 18.;
        let (nh, hh) = (note.size().y, hint.size().y);
        p.galley(pos2(x, y), note, th.ink);
        y += nh;
        if mode == Mode::Music {
            p.galley(pos2(x, y + 6.), hint, th.ink);
            y += 6. + hh;
        }
        y += 22.;
        let words: &[&str] = if self.bridge.scan.cams > 1 { &["Close", "Switch camera", "Choose a picture"] } else { &["Close", "Choose a picture"] };
        match buttons(ui, c, &p, r, y, "scan", words).map(|i| words[i]) {
            Some("Close") => acts.push(crate::Act::Bridge(Act::Scan(Do::Close))),
            Some("Switch camera") => acts.push(crate::Act::Bridge(Act::Scan(Do::Next))),
            Some(_) => acts.push(crate::Act::Bridge(Act::Scan(Do::Pick))),
            None => {}
        }
        if crate::cursor::motion() {
            ctx.request_repaint(); // (the frame breathing)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // the codes that open, and those that don't (the page's scanLink)
    #[test]
    fn only_the_services_codes_open() {
        assert_eq!(scan_link(" https://open.spotify.com/album/roadalbum0000000000000?si=x "), Some(("https://open.spotify.com/album/roadalbum0000000000000?si=x".into(), "Spotify")));
        assert_eq!(scan_link("spotify:track:crystalclear0000000000"), Some(("https://open.spotify.com/track/crystalclear0000000000".into(), "Spotify")));
        assert_eq!(scan_link("HTTP://Music.Apple.com/us/album/x/1"), Some(("https://music.apple.com/us/album/x/1".into(), "Apple Music")));
        assert_eq!(scan_link("https://music.youtube.com/watch?v=vid00001001").map(|x| x.1), Some("YouTube Music"));
        assert_eq!(scan_link("https://volodya-rua.github.io/NetherFlow/").map(|x| x.1), Some("NetherFlow"));
        assert_eq!(scan_link("https://www.youtube.com/watch?v=vid00001001"), None, "only YouTube Music's");
        assert_eq!(scan_link("https://evil@open.spotify.com/album/x"), None, "a name and password in it: not opened");
        assert_eq!(scan_link("https://open.spotify.com.evil.example/album/x"), None);
        assert_eq!(scan_link("ftp://open.spotify.com/x"), None);
        assert_eq!(scan_link("WIFI:S:home;T:WPA;P:secret;;"), None);
        assert_eq!(scan_link("spotify:artist:x"), None, "only a song's, an album's or a playlist's");
        // Sync everywhere's library code (the page's LIB_QR)
        assert_eq!(lib_code(" netherflow-library:1/ABCDEFGHJKMNPQRS\n"), Some("ABCDEFGHJKMNPQRS"));
        assert_eq!(lib_code("netherflow-library:1/abcdefghjkmnpqrs"), None, "its capitals, as the page's");
        assert_eq!(lib_code("netherflow-library:1/ABCDEFGHJKMNPQR"), None);
        assert_eq!(lib_code("netherflow-library:2/ABCDEFGHJKMNPQRS"), None);
        assert_eq!(lib_code("netherflow-library:1/ABCDEFGHJKMNPQR1"), None);
    }
}
