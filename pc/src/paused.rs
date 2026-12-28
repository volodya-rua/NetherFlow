// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// A paused song (the user's word, 16 Dec: "when the song is paused make the animations also pause keep this as an
// option"): the app's second clock, `flow`, keeps time for all that moves by itself — the background, the lyrics' looks,
// the ring, the edges, the timeline's idle wave, your pictures going round, the island's background. It is the app's own
// clock till Settings › Animations when paused says Pause: then it slows to a stop as the song pauses, and picks up as
// it plays. What you press and open keeps to the app's own clock: never stopped.
use crate::ui::{txt, Fam};
use crate::App;
use eframe::egui::{pos2, Align2, Color32, Rect};

pub const ROW: &str = "Animations when paused";
pub const MOVES: &[&str] = &["Keep moving", "Pause"];

/// How fast the clock runs after a frame of `dt` seconds, from `k` (1: as the app's own) toward 0 (stopping) or 1: about a
/// second to a stop, half of one back — the same at any frame rate.
pub(crate) fn ease(k: f32, stop: bool, dt: f32) -> f32 {
    let (to, over) = if stop { (0., 0.3) } else { (1., 0.15) };
    let k = k + (to - k) * (1. - (-dt / over).exp());
    if (k - to).abs() < 0.005 { to } else { k }
}

// ---------- what the song's page shows while it's paused ----------
// The user's word, 16 Dec: "add an option for custom thing to show up when the music is paused". A moment into a pause
// the stage — the lyrics, the cover — fades into it, and back as the song plays; the rest of the page stays.

pub const SCREEN: &str = "Paused screen";
pub const THINGS: &[&str] = &["Off", "Clock", "Cover", "Your words", "Your picture"];
/// Its own words or picture, changed: the row under it while one of them is picked.
pub const YOURS: &str = "On the paused screen";
const KEY: &str = "netherflow.pausescreen";
const WORDS: &str = "netherflow.pausewords";
const PICTURE: &str = "netherflow.pausepic";
/// How long into a pause it comes (seconds): a song only stopped and started again never shows it.
const AFTER: f64 = 0.6;

static KEPT: std::sync::Mutex<Vec<Option<String>>> = std::sync::Mutex::new(Vec::new()); // (a picture chosen, kept: its file's name; None: not one this computer reads)

/// The time and the date as this computer writes them (Windows' own settings).
fn clock() -> (String, String) {
    #[cfg(windows)]
    {
        use windows::core::PCWSTR;
        use windows::Win32::Globalization::{GetDateFormatEx, GetTimeFormatEx, DATE_LONGDATE, TIME_NOSECONDS};
        let (mut t, mut d) = ([0u16; 40], [0u16; 120]);
        let (nt, nd) = unsafe { (GetTimeFormatEx(PCWSTR::null(), TIME_NOSECONDS, None, PCWSTR::null(), Some(&mut t)), GetDateFormatEx(PCWSTR::null(), DATE_LONGDATE, None, PCWSTR::null(), Some(&mut d), PCWSTR::null())) };
        if nt > 1 && nd > 1 {
            return (String::from_utf16_lossy(&t[..nt as usize - 1]), String::from_utf16_lossy(&d[..nd as usize - 1]));
        }
    }
    // (elsewhere the clock where the person is, 24-hour — Linux's: local_ms)
    let m = crate::local_ms() / 60_000;
    (format!("{:02}:{:02}", m / 60 % 24, m % 60), crate::explore::local_now().0.to_string())
}

impl App {
    /// Settings › Animations when paused: whether a pause stops them — Pause when none is picked (the user's word, 23 Dec;
    /// Keep moving till then, kept as nothing). Both picks are kept ("On" Pause, "Off" Keep moving), so this never turns one.
    pub fn flow_stops(&self) -> bool {
        self.store.get("netherflow.pausestill") != "Off"
    }

    /// A song paused, and Pause picked. Not the song the app opened with, waiting for Play: nothing was paused there.
    pub fn flow_stopped(&self) -> bool {
        self.flow_stops() && !self.playing && self.resume.is_none() && self.pl.current.is_some()
    }

    /// Paused, with the background's motion Off, stopped by the pause, or less motion asked for: the timeline a still
    /// picture too.
    pub fn line_still(&self) -> bool {
        !self.playing && (self.bgq().still || !crate::cursor::motion() || self.flow_k == 0.)
    }

    /// A frame of it (screen.rs, before anything's drawn). What has just begun ends first (flow_hold): words coming in,
    /// a picture fading.
    pub fn flow_tick(&mut self) {
        let step = (self.t - self.flow_at).max(0.);
        self.flow_at = self.t;
        // (the Visualiser draws each frame over its last, from black at a new window size: it's let draw itself there)
        let size = self.ctx.input(|i| i.viewport_rect().size());
        if std::mem::replace(&mut self.flow_size, size) != size && self.view() == "Visualiser" {
            self.flow_for(1.5);
        }
        let stop = self.flow_stopped() && self.t >= self.flow_hold;
        self.flow_k = ease(self.flow_k, stop, step.min(0.1) as f32);
        self.flow += step * self.flow_k as f64;
        if self.playing {
            self.paused_at = self.t;
        } else if self.paused_pick() != THINGS[0] && self.t - self.paused_at <= AFTER {
            self.ctx.request_repaint(); // (drawn on till it comes)
        }
        self.paused_kept();
    }

    /// The sound now, as its spectrum — where a pause stops what moves, the last heard: what moves by it stands as it was
    /// (the Visualiser sank to black with the sound, before it stopped).
    pub fn flow_live(&mut self) -> Option<[u8; 512]> {
        if self.playing {
            // (the tests' music heard — NETHERFLOW_LOUD: a beat twice a second, the spectrum swelling with it —, for
            // pictures of what moves with the music, a test's sound being off)
            static LOUD: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
            let t = self.flow as f32;
            self.flow_heard = if *LOUD.get_or_init(|| std::env::var_os("NETHERFLOW_LOUD").is_some()) {
                Some(std::array::from_fn(|i| { let (x, beat) = (i as f32 / 512., (-(t * 2.).fract() * 7.).exp()); ((1. - x).powf(1.5) * (150. + 105. * beat) * (0.75 + 0.25 * (x * 37. + t * 3.).sin())) as u8 }))
            } else {
                self.eng.live().copied()
            };
        }
        self.flow_heard.filter(|_| self.playing || self.flow_stopped())
    }

    /// Something has begun that must end: the clock runs for `secs` more, whatever the song does.
    pub fn flow_for(&mut self, secs: f64) {
        self.flow_hold = self.flow_hold.max(self.t + secs);
    }

    fn paused_pick(&self) -> &'static str {
        THINGS.iter().copied().find(|t| *t == self.store.get(KEY)).unwrap_or(THINGS[0])
    }

    /// What shows on the song's page in the stage's place, now: the song paused a moment, and something picked that there
    /// is (your words, your picture). Not for the song the app opened with: nothing was paused there.
    pub fn paused_thing(&self) -> Option<&'static str> {
        let k = self.paused_pick();
        let there = match k {
            "Off" => false,
            "Your words" => !self.store.get(WORDS).is_empty(),
            "Your picture" => !self.store.get(PICTURE).is_empty(),
            _ => true,
        };
        (there && !self.playing && self.resume.is_none() && self.pl.current.is_some() && self.t - self.paused_at > AFTER).then_some(k)
    }

    /// Drawn in the stage's place, `mid` (screen.rs; its cover is the Cover view's own, drawn there).
    pub fn paused_stage(&mut self, c: &crate::screen::Cx, room: &mut u32, mid: Rect, thing: &str) {
        let (p, th, at) = (c.p.clone(), c.th, mid.center());
        match thing {
            "Clock" => {
                let (time, date) = clock();
                let t = |px: f32| txt(&time, px, Fam::Lyr(0), th.ink).ls(0.01);
                let most = 0.52 * mid.height();
                let px = most * (0.9 * mid.width() / t(most).width(&p)).min(1.);
                let small = (0.06 * mid.height()).clamp(18., 46.);
                t(px).paint(&p, pos2(at.x, at.y - small), Align2::CENTER_CENTER);
                txt(&date, small, Fam::SerifI, th.a).max(0.9 * mid.width()).paint(&p, pos2(at.x, at.y + 0.46 * px + 0.6 * small), Align2::CENTER_CENTER);
                // (drawn again as the minute turns, however still the rest is)
                c.ctx.request_repaint_after(std::time::Duration::from_millis(60_030 - (crate::epoch_ms() % 60_000) as u64));
            }
            "Your words" => {
                let words = self.store.get(WORDS).to_string();
                let t = |px: f32| txt(&words, px, Fam::Lyr(0), th.ink).ls(0.012).up().center().lh(1.08 * px).wrap(0.86 * mid.width()).ws(crate::fonts::now().ws);
                let mut px = 0.36 * mid.height();
                // (as large as fits: its longest word across, all its rows up and down)
                let word = words.split_whitespace().map(|w| txt(w, 100., Fam::Lyr(0), th.ink).ls(0.012).up().width(&p)).fold(1f32, f32::max) / 100.;
                px = px.min(0.86 * mid.width() / word);
                while px > 14. && t(px).galley(&p).size().y > 0.86 * mid.height() {
                    px *= 0.92;
                }
                t(px).paint(&p, at, Align2::LEFT_CENTER); // (its rows are centred on where they start)
            }
            "Your picture" => {
                let file = self.store.get(PICTURE).to_string();
                let from = self.store.dir().map_or_else(|| file.clone().into(), |d| d.join("paused").join(&file));
                let id = format!("pausedpic:{file}");
                self.own_picture(&c.ctx, &id, from, None, room);
                if let Some(Some((tex, ..))) = self.covers.get(&id) {
                    let k = (0.94 * mid.width() / tex.size_vec2().x).min(0.98 * mid.height() / tex.size_vec2().y);
                    let r = Rect::from_center_size(at, tex.size_vec2() * k);
                    let (tex, seen) = (tex.id(), crate::smooth::seen(tex.id()));
                    crate::pages::shadow(&p, r, 16., 30., 80., 0.45 * seen);
                    p.add(eframe::egui::epaint::RectShape::filled(r, 16., Color32::from_white_alpha((255. * seen) as u8)).with_texture(tex, Rect::from_min_max(pos2(0., 0.), pos2(1., 1.))));
                }
            }
            _ => {}
        }
    }

    /// Settings' row under Paused screen while it's your own words or picture: to change them.
    pub fn paused_rows(&self, out: &mut Vec<crate::settings::Row>) {
        let Some(i) = out.iter().position(|r| r.label == SCREEN) else { return };
        let row = |names, note: String| crate::settings::Row { label: YOURS, kind: crate::settings::Kind::Seg(names), cur: String::new(), note, live: true, soon: vec![] };
        match self.paused_pick() {
            "Your words" => out.insert(i + 1, row(&["Change words"], format!("Now: {}", Some(self.store.get(WORDS)).filter(|w| !w.is_empty()).unwrap_or("none yet")))),
            "Your picture" => out.insert(i + 1, row(&["Choose picture"], "One of your pictures, kept on this device only.".into())),
            _ => {}
        }
    }

    fn paused_screen_set(&mut self, v: &str) {
        self.store.set(KEY, if v == "Off" { "" } else { v });
        match v {
            "Your words" if self.store.get(WORDS).is_empty() => self.paused_words_ask(),
            "Your picture" if self.store.get(PICTURE).is_empty() => self.paused_picture_pick(),
            _ => {}
        }
    }

    fn paused_words_ask(&mut self) {
        self.ask = Some(crate::Ask { title: YOURS, action: "Save", value: self.store.get(WORDS).to_string(), song: None, rename: None, fresh: true });
    }
    /// Your own words for the paused screen, as kept (presets.rs).
    pub(crate) fn paused_words(&self) -> &str {
        self.store.get(WORDS)
    }
    /// The box's words saved (main.rs).
    pub fn paused_words_typed(&mut self, v: &str) {
        self.store.set(WORDS, v.trim().chars().take(80).collect::<String>());
    }

    // its picture chosen in Windows' box
    fn paused_picture_pick(&mut self) {
        if self.o.offscreen {
            return self.say("Choose a picture: Windows' file box isn't opened in a test");
        }
        let (dir, ctx) = (self.store.dir().map(|d| d.join("paused")), self.ctx.clone());
        std::thread::spawn(move || {
            if let Some(f) = crate::edges::file_box("Pictures", crate::edges::PICTURES).into_iter().next() {
                KEPT.lock().unwrap_or_else(|e| e.into_inner()).push(crate::folderpics::keep(&f, dir.as_deref(), 1920));
                ctx.request_repaint();
            }
        });
    }

    // a picture chosen, kept on its thread: the one it shows, the one before let go
    fn paused_kept(&mut self) {
        for k in std::mem::take(&mut *KEPT.lock().unwrap_or_else(|e| e.into_inner())) {
            let Some(name) = k else {
                self.say("That picture couldn't be opened");
                continue;
            };
            let old = self.store.get(PICTURE).to_string();
            if let Some(d) = self.store.dir().filter(|_| crate::folderpics::bare(&old)) {
                let _ = std::fs::remove_file(d.join("paused").join(&old));
            }
            self.covers.remove(&format!("pausedpic:{old}"));
            self.store.set(PICTURE, name);
        }
    }

    /// The rows as kept; a choice pressed (main.rs's part_row and part_set).
    pub fn paused_row(&self, label: &str) -> Option<String> {
        match label {
            ROW => Some(MOVES[self.flow_stops() as usize].to_string()),
            SCREEN => Some(self.paused_pick().to_string()),
            YOURS => Some(String::new()),
            _ => None,
        }
    }
    pub fn paused_set(&mut self, label: &str, v: &str) -> bool {
        match label {
            ROW if MOVES.contains(&v) => self.store.set("netherflow.pausestill", if v == MOVES[1] { "On" } else { "Off" }),
            SCREEN if THINGS.contains(&v) => self.paused_screen_set(v),
            YOURS if v == "Change words" => self.paused_words_ask(),
            YOURS if v == "Choose picture" => self.paused_picture_pick(),
            // (the tests: the words as typed in the box, a picture as if chosen in Windows')
            YOURS => match v.strip_prefix("file=") {
                Some(f) => {
                    let kept = crate::folderpics::keep(f.as_ref(), self.store.dir().map(|d| d.join("paused")).as_deref(), 1920);
                    KEPT.lock().unwrap_or_else(|e| e.into_inner()).push(kept);
                }
                None => self.paused_words_typed(v),
            },
            _ => return false,
        }
        true
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn it_stops_in_about_a_second_and_comes_back_at_any_rate() {
        for hz in [30., 60., 144.] {
            let (mut k, mut gone) = (1f32, 0f32);
            for _ in 0..(hz * 2.) as usize {
                k = super::ease(k, true, 1. / hz);
                gone += k / hz;
            }
            assert!(k == 0. && (0.25..0.35).contains(&gone), "{hz} Hz: {k} {gone}");
            for _ in 0..hz as usize {
                k = super::ease(k, false, 1. / hz);
            }
            assert!(k == 1., "{hz} Hz: {k}");
        }
    }
}
