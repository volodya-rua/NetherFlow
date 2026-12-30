// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
//! What plays, said in a few words: where its sound comes from and what it is — the small tag after the song's name
//! (screen.rs; a phone's: Player.kt) and the Sound panel's "Playing now". The user's word, 30 Dec: "a tag showing the
//! quality of the music like Opus … and … which source like the offline file, youtube or where the audio is playing from".
use crate::model::Track;
use crate::tags::Sound;
use crate::ui::{self, fade, txt, Fam, Th, Txt};
use crate::uploads::Ready;
use crate::App;
use eframe::egui::{self, pos2, vec2, Align2, Color32, CornerRadius, Painter, Pos2, Rect, Stroke, StrokeKind};
use serde_json::{json, Value};
use std::sync::Arc;

/// Settings › Quality tag.
pub const TAG: &str = "Quality tag";

/// What plays: where from, and the same shorter; its sound's kind and its number — "" for what isn't known.
#[derive(Default, Debug, PartialEq)]
pub struct Plays {
    src: &'static str,
    short: &'static str,
    kind: &'static str,
    num: String,
    /// On this device: your own file, or a song saved here.
    here: bool,
    /// Nothing of the recording left out (FLAC, ALAC, WAV).
    full: bool,
    /// All of it, a sentence's end: "Playing now: …".
    say: String,
}

/// What's known of it (App.plays).
#[derive(Default)]
pub struct State {
    // (told of which: the load, its song, the stream found for it; on a TV; not played yet, and saved; what the TV has, known)
    of: (u64, String, Option<(u64, u64)>, (bool, bool, bool)),
    n: u64, // (a file read late is no other song's)
    now: Option<Arc<Plays>>,
    pub(crate) last: Option<Arc<Plays>>, // (the last one known: its room kept while the next song's sound is looked for)
    at: f64, // (since when: the tag fades in)
}

fn audius() -> Plays {
    Plays { src: "Audius", short: "Audius", kind: "MP3", num: "320".into(), say: "from Audius, MP3 at 320 kbps".into(), ..Default::default() }
}

// a TV's: by the address it has the song from ("": YouTube's — which of its sounds isn't known here)
fn on_tv(t: &Track, url: &str) -> Plays {
    if t.ep.is_empty() && !url.contains("audius.co") {
        return Plays { src: "YouTube", short: "YT", say: "from YouTube".into(), ..Default::default() };
    }
    stream(t, &Ready { url: url.into(), vid: String::new(), itag: 0, mime: crate::shows::kind_of("", url).into(), bitrate: 0, dur: 0., loud: 0. })
}

// a stream's: what was found for the song
fn stream(t: &Track, f: &Ready) -> Plays {
    let say = |head: &str, q: String| if q.is_empty() { head.to_string() } else { format!("{head}, {q}") };
    if f.url.contains("audius.co") {
        return audius(); // (ahead.rs: its address, through the app's door)
    }
    let m = f.mime.to_lowercase();
    if !f.vid.is_empty() || f.itag > 0 {
        let kind = if m.contains("opus") || m.contains("webm") || [249, 250, 251].contains(&f.itag) { "Opus" } else { "AAC" };
        // (its own average bitrate, as YouTube reports it — Opus 251 runs ~125–150 kbps, not the 160 it peaks at; not said:
        // the most its kind has, in the sentence alone)
        let num = if f.bitrate > 8000 { (f.bitrate as f64 / 1000.).round().to_string() } else { String::new() };
        let most = [(251, 160), (250, 70), (249, 50), (140, 128), (139, 48)].iter().find(|x| x.0 == f.itag).map_or(if kind == "Opus" { 160 } else { 128 }, |x| x.1);
        let q = if num.is_empty() { format!("{kind} at up to {most} kbps") } else { format!("{kind} at {num} kbps") };
        return Plays { src: "YouTube", short: "YT", kind, num, say: say("from YouTube", q), ..Default::default() };
    }
    let (src, short, head) = match t.id.get(..3) {
        Some("rd:") => ("Radio", "Radio", "live from the station"),
        Some("bk:") => ("Audiobook", "Book", "from the Internet Archive"),
        Some("lv:") => ("Concert", "Live", "from the Internet Archive"),
        _ if !t.ep.is_empty() => ("Podcast", "Podcast", "from the podcast"),
        _ => ("Online", "Online", "from the internet"),
    };
    // (a station's: the directory's word for it — it may have none)
    let m = if src == "Radio" { t.ep.rsplit('|').next().unwrap_or("").to_lowercase() } else { m };
    let kind = [("flac", "FLAC"), ("opus", "Opus"), ("ogg", "Ogg"), ("vorbis", "Ogg"), ("aac", "AAC"), ("mp4", "AAC"), ("mp3", "MP3"), ("mpeg", "MP3"), ("wav", "WAV")].iter().find(|k| m.contains(k.0)).map_or("", |k| k.1);
    Plays { src, short, kind, full: matches!(kind, "FLAC" | "WAV"), say: say(head, kind.into()), ..Default::default() }
}

// a file's: your `own`, or the copy of a song saved here
fn file(own: bool, s: &Sound) -> Plays {
    let khz = (s.rate as f64 / 100.).round() / 10.;
    let (num, q) = match s {
        Sound { full: true, bits: 1.., rate: 1.., .. } => (format!("{}/{khz}", s.bits), format!(", {}, {} bit, {khz} kHz, lossless", s.kind, s.bits)),
        Sound { full: true, .. } => (String::new(), format!(", {}, lossless", s.kind)),
        Sound { kbps: 1.., .. } => (s.kbps.to_string(), format!(", {} at {} kbps", s.kind, s.kbps)),
        _ => (String::new(), if s.kind.is_empty() { String::new() } else { format!(", {}", s.kind) }),
    };
    let (src, short, head) = if own { ("Offline file", "File", "your own file") } else { ("Saved", "Saved", "saved on this device") };
    Plays { src, short, kind: s.kind, num, here: true, full: s.full, say: format!("{head}{q}") }
}

impl Plays {
    // its two cells' words: 0 all of them, 1 without the number, 2 short
    fn cells(&self, by: usize) -> (&'static str, String) {
        (if by == 2 { self.short } else { self.src }, if by == 0 && !self.num.is_empty() { format!("{} {}", self.kind, self.num) } else { self.kind.into() })
    }
}

fn words(s: &str, col: Color32) -> Txt<'_> {
    txt(s, 9., Fam::Mono, col).ls(0.1).up() // (as the library's rows have their Lyrics tag: lyrics.rs, lyrics_mark)
}

// how wide each cell is: 6 at each side of its words
fn wide(p: &Painter, t: &Plays, by: usize) -> [f32; 2] {
    let (a, b) = t.cells(by);
    let k = p.pixels_per_point();
    let w = |s: &str| if s.is_empty() { 0. } else { ((words(s, Color32::WHITE).css_width(p) + 12.) * k).round() / k }; // (whole pixels: its lines sharp)
    [w(a), w(&b)]
}

impl App {
    /// What plays, told anew when that changes (every frame: a look at it); a file's read on a thread of its own.
    pub(crate) fn plays_tick(&mut self) {
        let f = self.fs.as_ref().or_else(|| self.cast_ready());
        let c = self.pl.current.as_ref();
        let (load, id, found) = (self.load, c.map_or("", |c| c.id.as_str()), f.map(|f| (f.itag, f.bitrate)));
        let how = (self.casting(), self.resume.is_some() && self.saved.has(id), self.cast_from().is_some());
        let was = &self.plays.of;
        if was.0 == load && was.1 == id && (was.2, was.3) == (found, how) {
            return;
        }
        let now = match (c, f) {
            (Some(c), _) if how.0 && how.2 && c.src.is_empty() && self.saved_file(c).is_some() => self.cast_from().map(|u| on_tv(c, u)),
            // (a TV has a song saved here from elsewhere: told once it's known from where — cast.rs)
            (Some(c), None) if how.0 && c.src.is_empty() => self.cast_from().map(|u| on_tv(c, u)),
            (Some(c), Some(f)) if how.0 && !f.vid.is_empty() => Some(on_tv(c, "")),
            (Some(c), Some(f)) => Some(stream(c, f)),
            _ => None,
        };
        let (of, now) = ((load, id.to_string(), found, how), now.map(Arc::new));
        let file_at = c.filter(|c| now.is_none() && !(how.0 && c.src.is_empty())).and_then(|c| match c.src.is_empty() {
            false => Some((c.src.clone(), c.dur, true)),
            true => self.saved_file(c).map(|f| (f, self.saved_upload(c).map_or(c.dur, |u| u.1), false)),
        });
        // (the same song from its file once more — Play on one at rest, a list of one going round —: its tag stays, read anew)
        let stays = self.plays.now.take().filter(|p| file_at.is_some() && p.here && self.plays.of.1 == of.1);
        let at = if stays.is_some() { self.plays.at } else { self.t };
        let now = now.or(stays);
        let last = now.clone().or(self.plays.last.take());
        self.plays = State { of, n: self.plays.n + 1, now, last, at };
        if let Some((path, dur, own)) = file_at {
            let (tx, ctx, n) = (self.tx.clone(), self.ctx.clone(), self.plays.n);
            std::thread::spawn(move || {
                if let Some(s) = crate::tags::sound(std::path::Path::new(&path), dur) {
                    let _ = tx.send(crate::Msg::Plays(n, file(own, &s)));
                    ctx.request_repaint();
                }
            });
        }
    }

    pub(crate) fn plays_file(&mut self, n: u64, p: Plays) {
        if n == self.plays.n && self.plays.now.as_deref() != Some(&p) {
            let p = Some(Arc::new(p));
            (self.plays.now, self.plays.last, self.plays.at) = (p.clone(), p, self.t);
        }
    }

    /// Where what's playing comes from and at what quality, for "Playing now: …"; "" with nothing known of it.
    pub(crate) fn quality_now(&self) -> String {
        self.plays.now.as_ref().map_or(String::new(), |p| p.say.clone())
    }

    fn tag_on(&self) -> bool {
        self.pl.current.is_some() && self.knob(TAG) != "Off"
    }

    /// The tests' word on it.
    pub(crate) fn tag_line(&self) -> String {
        match &self.plays.now {
            Some(p) if self.tag_on() => { let c = p.cells(0); format!("{} | {} | here {} | lossless {}", c.0, c.1, p.here, p.full) }
            _ => "-".into(),
        }
    }

    /// The phone's: where from, the same shorter, the sound's kind, its number, on this device, nothing left out; and whether
    /// it's this song's (no: the last one's, its room kept till this one's is known).
    pub(crate) fn tag_json(&self) -> Value {
        self.plays.last.as_ref().filter(|_| self.tag_on()).map_or(Value::Null, |p| json!([p.src, p.short, p.kind, p.num, p.here, p.full, self.plays.now.is_some()]))
    }

    /// Which of its forms the tag has where the song's name, `name` wide, has `room`: the fullest that leaves the name whole,
    /// else the shortest — none where even that cuts a name that's whole without it, `least` wide in its smallest letters —; and
    /// what of the room it takes, the gap before it too (0: none) — while a song's sound is still looked for, what the last
    /// one's would: the name stays as it is as its tag comes.
    pub(crate) fn tag_room(&self, p: &Painter, room: f32, name: f32, least: f32) -> (usize, f32) {
        if !self.tag_on() || room < 200. {
            return (2, 0.);
        }
        let w = |by: usize| self.plays.last.as_ref().map_or([143., 115., 81.][by], |t| wide(p, t, by).iter().sum::<f32>() + 12.);
        let by = (0..2).find(|&by| name + w(by) <= room).unwrap_or(2);
        (by, if least <= room && least + w(by) > room { 0. } else { w(by) })
    }

    /// The tag, from `at` on (its left, its middle): where the song plays from | what its sound is. On this device: in the mood's
    /// colour; nothing left out: that cell filled. The rest of it said under the pointer. Where it is.
    pub(crate) fn tag(&mut self, ui: &mut egui::Ui, p: &Painter, th: &Th, by: usize, at: Pos2) -> Option<Rect> {
        let t = self.plays.now.clone().filter(|_| self.tag_on())?;
        let k = if crate::cursor::motion() { ((self.t - self.plays.at) / 0.4).clamp(0., 1.) as f32 } else { 1. }; // (it fades in)
        if k < 1. {
            ui.ctx().request_repaint();
        }
        let mut p = p.clone();
        p.multiply_opacity(k);
        let (ink, line) = if t.here { (th.a, fade(th.a, 0.6)) } else { (th.ink(0.62), th.ink(0.34)) };
        let ([a, b], (from, what)) = (wide(&p, &t, by), t.cells(by));
        let r = Rect::from_min_size(pos2(p.round_to_pixel_center(at.x), p.round_to_pixel_center(at.y - 7.)), vec2(a + b, 14.));
        let y = r.center().y + 0.7;
        words(from, ink).paint(&p, pos2(r.left() + 6., y), Align2::LEFT_CENTER);
        if b > 0. {
            let c = Rect::from_min_max(pos2(r.left() + a, r.top()), r.max);
            if t.full {
                p.rect_filled(c, CornerRadius { nw: 0, ne: 4, sw: 0, se: 4 }, ink);
            } else {
                p.vline(c.left(), c.y_range(), Stroke::new(1., line));
            }
            words(&what, if t.full { ui::mix(th.bg, Color32::BLACK, 0.4) } else { ink }).paint(&p, pos2(c.left() + 6., y), Align2::LEFT_CENTER);
        }
        p.rect_stroke(r, 4., Stroke::new(1., line), StrokeKind::Middle);
        let mut say = t.say.clone();
        say[..1].make_ascii_uppercase();
        ui.interact(crate::place::to(r.expand(3.)), egui::Id::unique("quality-tag"), egui::Sense::hover()).on_hover_text(say);
        Some(r)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // each kind of song told as what it is: where it's from, its kind and number, on this device or not, and in a sentence
    #[test]
    fn a_tag_says_where_a_song_plays_from() {
        let t = |id: &str, ep: &str| Track { id: id.into(), ep: ep.into(), ..Default::default() };
        let r = |url: &str, vid: &str, itag, mime: &str, bitrate| Ready { url: url.into(), vid: vid.into(), itag, mime: mime.into(), bitrate, dur: 200., loud: 0. };
        let s = |t: &Track, f: &Ready| { let p = stream(t, f); (p.cells(0), p.cells(2), p.here, p.full, p.say) };
        let is = |a: &'static str, b: &str, c: &'static str, d: &str, full, say: &str| ((a, b.to_string()), (c, d.to_string()), false, full, say.to_string());
        assert_eq!(s(&t("yt:1", ""), &r("x", "v", 251, "audio/webm; codecs=\"opus\"", 141200)), is("YouTube", "Opus 141", "YT", "Opus", false, "from YouTube, Opus at 141 kbps"));
        assert_eq!(s(&t("yt:1", ""), &r("x", "v", 140, "audio/mp4; codecs=\"mp4a.40.2\"", 0)), is("YouTube", "AAC", "YT", "AAC", false, "from YouTube, AAC at up to 128 kbps"));
        assert_eq!(s(&t("au:1", ""), &r("https://api.audius.co/v1/tracks/1/stream", "", 0, "audio/mpeg", 0)), is("Audius", "MP3 320", "Audius", "MP3", false, "from Audius, MP3 at 320 kbps"));
        assert_eq!(s(&t("ep:1", "https://x.example/1.mp3"), &r("x", "", 0, "audio/mpeg", 0)), is("Podcast", "MP3", "Podcast", "MP3", false, "from the podcast, MP3"));
        assert_eq!(s(&t("ep:1", "https://x.example/1"), &r("x", "", 0, crate::shows::kind_of("", "https://x.example/1"), 0)), is("Podcast", "", "Podcast", "", false, "from the podcast"), "neither its feed nor its name says its kind");
        // (a TV's: by the address it was given)
        let tv = |t: &Track, u: &str| { let p = on_tv(t, u); (p.cells(0), p.say) };
        assert_eq!(tv(&t("yt:1", ""), ""), (("YouTube", String::new()), "from YouTube".into()));
        assert_eq!(tv(&t("yt:1", ""), "https://rr1.googlevideo.com/videoplayback?id=v"), (("YouTube", String::new()), "from YouTube".into()));
        assert_eq!(tv(&t("yt:1", ""), "https://api.audius.co/v1/tracks/1/stream"), (("Audius", "MP3 320".into()), "from Audius, MP3 at 320 kbps".into()));
        assert_eq!(tv(&t("ep:1", "https://x.example/1.mp3?a=b"), "https://x.example/1.mp3?a=b"), (("Podcast", "MP3".into()), "from the podcast, MP3".into()));
        assert_eq!(tv(&t("lv:1", "https://archive.org/download/a/1.ogg"), "https://archive.org/download/a/1.ogg"), (("Concert", "Ogg".into()), "from the Internet Archive, Ogg".into()));
        assert_eq!(s(&t("rd:1", "radio:1|AAC+"), &r("x", "", 0, "audio/aac", 0)), is("Radio", "AAC", "Radio", "AAC", false, "live from the station, AAC"));
        assert_eq!(s(&t("rd:1", "radio:1|UNKNOWN"), &r("x", "", 0, "audio/mpeg", 0)), is("Radio", "", "Radio", "", false, "live from the station"), "its kind isn't known: none said");
        let f = |own, kind, full, bits, rate, kbps| { let p = file(own, &Sound { kind, full, bits, rate, kbps }); (p.src, p.cells(0).1, p.here, p.full, p.say) };
        assert_eq!(f(true, "FLAC", true, 24, 96000, 0), ("Offline file", "FLAC 24/96".into(), true, true, "your own file, FLAC, 24 bit, 96 kHz, lossless".into()));
        assert_eq!(f(true, "WAV", true, 16, 44100, 0), ("Offline file", "WAV 16/44.1".into(), true, true, "your own file, WAV, 16 bit, 44.1 kHz, lossless".into()));
        assert_eq!(f(true, "MP3", false, 0, 44100, 320), ("Offline file", "MP3 320".into(), true, false, "your own file, MP3 at 320 kbps".into()));
        assert_eq!(f(false, "Opus", false, 0, 48000, 138), ("Saved", "Opus 138".into(), true, false, "saved on this device, Opus at 138 kbps".into()));
        assert_eq!(f(true, "", false, 0, 0, 0), ("Offline file", String::new(), true, false, "your own file".into()));
    }
}
