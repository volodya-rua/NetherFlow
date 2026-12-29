// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// The Sound panel's moods: Dream mode, Drift off (a sleep timer that fades the music soft, dark and slow before it
// pauses), Wake up (a set time it starts the last song from silence), and the audio profiles. The rows are eq.rs's; the
// engine does the sound (sound/src/mood.rs) — this keeps the clocks and tells it one number, how far down the music is.
use crate::{Act, App};
use eframe::egui;
use serde_json::json;
use std::time::{Duration, Instant};

/// How long the music takes to come back after a wake-up, and the longest a timer's fade lasts, s.
const WAKE_S: f64 = 90.;
const FADE_S: f64 = 120.;

/// Drift off's and Wake up's own choice: a length or a time the user sets. Its number is kept (the timer's minutes, the
/// wake-up's "HH:MM"); Wake up's choice is kept under its own name ("own": your own time).
pub const OWN: &str = "Your own";
const WAKE: &str = "netherflow.wakeup";
const DRIFT_OWN: &str = "netherflow.driftown";
const WAKE_OWN: &str = "netherflow.wakeown";

/// One of a row's own choices (not a time or a length of the user's).
fn preset(label: &str, v: &str) -> bool {
    crate::eq::ROWS.iter().any(|r| r.0 == label && r.1.contains(&v))
}

/// Minutes into the day as "HH:MM".
pub fn hhmm(m: u32) -> String {
    format!("{:02}:{:02}", m / 60 % 24, m % 60)
}

#[derive(Default)]
pub struct Mood {
    pub drift: String,          // (Drift off's choice: not kept — a timer doesn't outlive the app)
    until: Option<Instant>,     // (the timer's end)
    total: f64,                 // (and how long it was set for, s)
    song: bool,                 // (End of song)
    song_id: String,            // (End of song: the song it is waiting on, and how long that one had left at the last look, s)
    song_left: f64,
    hold: Option<Instant>,      // (a timer's pause just pressed: the depth kept till the pause's own fade-out is done)
    wake: Option<Instant>,      // (a wake-up's start: the music coming back)
    woke: i64,                  // (the day it last woke the music)
    sent: String,               // (what the engine was last told)
    pub line: String,
}

/// The depth (0 whole … 1 gone) a timer with `left` s to go is at, its fade `fade` s long.
pub fn ramp(left: f64, fade: f64) -> f64 {
    (1. - left / fade.max(1.)).clamp(0., 1.)
}

/// End of song's time left: 0 where the app has moved on from the song it waits on near its end, or in a mix (a mix hands
/// over as it ends — up to some 20 s before a quiet ending —, so the clock would show the next song); a song picked
/// by hand mid-way is waited on instead.
fn song_left(m: &mut Mood, id: &str, left: f64, mixing: bool) -> f64 {
    let gone = m.song_id != id && !m.song_id.is_empty() && (mixing || m.song_left < 12.);
    (m.song_id, m.song_left) = (id.into(), if gone { 0. } else { left });
    m.song_left
}

/// "HH:MM" (or "H:MM") as minutes into the day.
pub fn hm(s: &str) -> Option<u32> {
    let (h, m) = s.split_once(':')?;
    let (h, m) = (h.parse::<u32>().ok()?, m.parse::<u32>().ok()?);
    (h < 24 && m < 60).then_some(h * 60 + m)
}

/// A timer's length in minutes ("30 min", or any number a test gives).
fn minutes(s: &str) -> Option<f64> {
    s.strip_suffix(" min")?.trim().parse::<f64>().ok().filter(|m| *m > 0.)
}

/// The day and the minute of it, on this computer's clock.
fn now_hm() -> (i64, u32) {
    #[cfg(windows)]
    {
        use windows::core::w;
        use windows::Win32::Globalization::{GetTimeFormatEx, LOCALE_NAME_INVARIANT, TIME_FORMAT_FLAGS};
        let mut b = [0u16; 8];
        let n = unsafe { GetTimeFormatEx(LOCALE_NAME_INVARIANT, TIME_FORMAT_FLAGS(0), None, w!("HH:mm"), Some(&mut b)) };
        if let (true, Some(m)) = (n > 1, hm(&String::from_utf16_lossy(&b[..(n.max(1) - 1) as usize]))) {
            return (crate::explore::local_now().0, m);
        }
    }
    // (elsewhere the clock where the person is — a phone's, a TV's, Linux's: local_ms)
    let s = crate::local_ms() / 1000;
    ((s / 86400) as i64, (s / 60 % 1440) as u32)
}

impl App {
    /// A press on one of the mood rows: done (false: not one of them).
    pub fn mood_set(&mut self, label: &str, v: &str) -> bool {
        // (Your own, with its minutes or its time — "Your own 25 min", "Your own 06:47" —, or as last set)
        let (own, v) = match v.strip_prefix(OWN) {
            Some(x) => (true, x.trim()),
            None => (false, v),
        };
        match label {
            "Dream mode" | "Audio profile" => self.store.set(crate::eq::key(label), if v == "Off" { "" } else { v }),
            "Wake up" => {
                // (Your own: its time kept; a time of the user's that's none of the row's own is theirs too)
                if own || hm(v).is_some_and(|_| !preset(label, v)) {
                    if let Some(m) = hm(v) {
                        self.store.set(WAKE_OWN, hhmm(m));
                    }
                    self.store.set(WAKE, "own");
                } else if v == "Off" || hm(v).is_some() {
                    self.store.set(WAKE, if v == "Off" { "" } else { v });
                } else {
                    return true;
                }
                self.eq.mood.woke = 0;
            }
            "Drift off" => {
                let m = &mut self.eq.mood;
                (m.until, m.song, m.drift) = (None, false, "Off".into());
                m.song_id.clear();
                let own = own || minutes(v).is_some_and(|_| !preset(label, v));
                if v == "End of song" {
                    (m.song, m.drift) = (true, v.into());
                } else if own {
                    if let Some(min) = minutes(v) {
                        self.store.set(DRIFT_OWN, min.to_string());
                    }
                    let total = self.mood_own().0 * 60.;
                    let m = &mut self.eq.mood;
                    (m.total, m.until, m.drift) = (total, Some(Instant::now() + Duration::from_secs_f64(total)), OWN.into());
                } else if let Some(min) = minutes(v) {
                    m.total = min * 60.;
                    m.until = Some(Instant::now() + Duration::from_secs_f64(m.total));
                    m.drift = v.into();
                } else if v != "Off" {
                    return true;
                }
            }
            _ => return false,
        }
        true
    }

    /// Drift off's and Wake up's choices in force.
    pub fn mood_row(&self, label: &str) -> Option<String> {
        match label {
            "Drift off" => Some(if self.eq.mood.drift.is_empty() { "Off".into() } else { self.eq.mood.drift.clone() }),
            "Wake up" => {
                let w = self.store.get(WAKE);
                Some((if w == "own" || hm(w).is_some_and(|_| !preset(label, w)) { OWN } else if hm(w).is_some() { w } else { "Off" }).to_string())
            }
            _ => None,
        }
    }

    /// Your own timer's minutes, and your own wake-up time (minutes into the day): as last set, or 20 min and 07:15.
    pub fn mood_own(&self) -> (f64, u32) {
        let w = self.store.get(WAKE);
        let at = if hm(w).is_some_and(|_| !preset("Wake up", w)) { w } else { self.store.get(WAKE_OWN) };
        (self.store.get(DRIFT_OWN).parse::<f64>().ok().filter(|m| *m > 0.).unwrap_or(20.), hm(at).unwrap_or(435))
    }

    /// The wake-up time in force, minutes into the day.
    fn wake_at(&self) -> Option<u32> {
        let w = self.store.get(WAKE);
        if w == "own" { Some(self.mood_own().1) } else { hm(w) }
    }

    /// What's left of the timer, for the row's note.
    pub fn mood_left(&self) -> String {
        let m = &self.eq.mood;
        let left = match (m.until, m.song) {
            (Some(u), _) => u.saturating_duration_since(Instant::now()).as_secs(),
            (None, true) => {
                let (t, d) = self.clock();
                (d - t).max(0.) as u64
            }
            _ => return String::new(),
        };
        format!(" Time left: {}:{:02}.", left / 60, left % 60)
    }

    /// Every frame: the timers, and the engine told the depth when it moves (or a mood row's choice has changed).
    pub fn mood_tick(&mut self, ctx: &egui::Context) {
        let (now, mut snap) = (Instant::now(), false);
        // (Wake up's time was kept under Hey NetherFlow's name once, and each undid the other: moved to its own)
        if hm(self.store.get("netherflow.wake")).is_some() && self.store.get(WAKE).is_empty() {
            let old = self.store.get("netherflow.wake").to_string();
            self.store.set(WAKE, old);
            self.store.set("netherflow.wake", "");
        }
        // (Wake up: its minute, once a day, the app open — the last song carried on from silence)
        if let Some(target) = self.wake_at() {
            let (day, min) = now_hm();
            if self.eq.mood.woke != day && min >= target && min < target + 3 {
                self.eq.mood.woke = day;
                if !self.playing && (self.pl.current.is_some()) {
                    self.eng.send(json!({ "op": "mood", "dream": self.eq_choice("Dream mode"), "drift": 1.0, "profile": self.eq_choice("Audio profile"), "tune": self.profile_tune(), "snap": true }));
                    self.eq.mood.wake = Some(now);
                    self.act(ctx, Act::Toggle);
                    snap = true;
                }
            }
            ctx.request_repaint_after(Duration::from_secs(1));
        }
        let m = &mut self.eq.mood;
        let mut d = 0f64;
        if let Some(w) = m.wake {
            let e = now.duration_since(w).as_secs_f64();
            if e >= WAKE_S {
                m.wake = None;
            }
            d = 1. - (e / WAKE_S).min(1.);
        }
        let (t, dur) = self.clock();
        let mixing = self.mixing();
        let m = &mut self.eq.mood;
        let timed = match (m.until, m.song) {
            (Some(u), _) => Some((u.saturating_duration_since(now).as_secs_f64(), (m.total * 0.5).min(FADE_S))),
            (None, true) if self.playing && dur > 0. => {
                let id = self.pl.current.as_ref().map_or("", |t| t.id.as_str());
                Some((song_left(m, id, (dur - t - 1.).max(0.), mixing), 45f64.min(dur * 0.5)))
            }
            _ => None,
        };
        if let Some((left, fade)) = timed {
            d = d.max(ramp(left, fade));
            ctx.request_repaint_after(Duration::from_secs(1));
            if left <= 0. {
                (m.until, m.song, m.drift) = (None, false, "Off".into());
                if self.playing {
                    self.act(ctx, Act::Toggle);
                } else {
                    self.radio_act(ctx, crate::radio::Act::Stay); // (a song waited for just then: it doesn't start by itself in the night)
                }
                self.eq.mood.hold = Some(now + Duration::from_millis(1000));
                self.say("Drift off: paused");
            }
        }
        // (the pause fades out over 0.45 s: the depth stays till it's done, then goes with no swell — nothing plays; Play
        // pressed in it ends it, the depth easing back as the song comes in)
        let m = &mut self.eq.mood;
        if let Some(h) = m.hold {
            if now < h && !self.playing {
                d = 1.;
                ctx.request_repaint_after(h - now + Duration::from_millis(50));
            } else {
                (m.hold, snap) = (None, !self.playing);
            }
        }
        // (a fade under way on a phone, out of sight too: its steps ten a second, as before)
        if d > 0. && d < 1. && crate::phone::on() {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
        let v = json!({ "op": "mood", "dream": self.eq_choice("Dream mode"), "drift": (d * 500.).round() / 500., "profile": self.eq_choice("Audio profile"), "tune": self.profile_tune(), "snap": snap });
        let (msg, quiet) = (v.to_string(), d == 0. && !snap && v["dream"] == "Off" && v["profile"] == "Off");
        let m = &mut self.eq.mood;
        if msg != m.sent && !(m.sent.is_empty() && quiet) {
            (m.line, m.sent) = (msg.clone(), msg);
            self.eng.send(v);
        }
        // (paused, the sound's output rests after a minute, and the computer can sleep — never with Wake up set: its
        // running is what keeps the computer awake for it —, nor while songs are being saved, a mix crosses, a TV plays or
        // is looked for, others listen along, or the sound goes where it's slow to come back: a phone's Bluetooth, a TV's
        // HDMI. Nor while a song or a download is waited for: the computer, asleep, would never carry on with it — not a
        // phone, whose processor it'd keep running all night offline: the connection's return wakes that one)
        use crate::people::together::Role;
        let alone = self.people.tg.role == Role::Off && self.people.tg.coming == Role::Off;
        let waits = !crate::phone::on() && (self.radio_waiting() || self.saved.waits());
        let busy = self.playing || mixing || waits || self.saved.coming() || self.casting() || self.cast.looking || !self.phone.own.bt.is_empty() || crate::phone::tv() || self.voice_hears();
        self.eng.rest(alone && !busy && self.wake_at().is_none());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // a timer's fade: nothing until its last stretch, then evenly down to gone
    #[test]
    fn the_fade_runs_over_the_last_part_only() {
        assert_eq!(ramp(600., 120.), 0.);
        assert_eq!(ramp(120., 120.), 0.);
        assert!((ramp(60., 120.) - 0.5).abs() < 1e-9);
        assert_eq!(ramp(0., 120.), 1.);
        assert_eq!(ramp(-3., 120.), 1.);
    }

    #[test]
    fn times_and_minutes_read() {
        assert_eq!(hm("07:30"), Some(450));
        assert_eq!(hm("7:05"), Some(425));
        assert_eq!(hm("24:00"), None);
        assert_eq!(hm("soon"), None);
        assert_eq!(minutes("45 min"), Some(45.));
        assert_eq!(minutes("0.5 min"), Some(0.5));
        assert_eq!(minutes("End of song"), None);
    }

    // Wake up's minute is of the clock where the person is, as the app's other times (off Windows it was Greenwich's)
    #[test]
    fn the_minute_is_of_the_clock_here() {
        let (was, (day, min), is) = (crate::explore::local_now(), now_hm(), crate::explore::local_now());
        assert!([was, is].contains(&(day, min / 60)));
    }

    // Your own: any time of day, any number of minutes — kept as typed, read back the same
    #[test]
    fn your_own_times_read_back() {
        assert_eq!(hhmm(hm("6:47").unwrap()), "06:47");
        assert_eq!(hhmm(23 * 60 + 59), "23:59");
        assert!(preset("Wake up", "07:00") && !preset("Wake up", "06:47"));
        assert!(preset("Drift off", "30 min") && !preset("Drift off", "25 min"));
        assert!(crate::eq::ROWS.iter().filter(|r| r.0 == "Drift off" || r.0 == "Wake up").all(|r| r.1.contains(&OWN)));
    }

    // End of song: the app moving on near the end (a mix) ends the wait; a hand-picked song mid-way is waited on instead
    #[test]
    fn end_of_song_follows_the_song_not_the_clock() {
        let mut m = Mood::default();
        assert_eq!(song_left(&mut m, "a", 200., false), 200.); // (first look: bound to a)
        assert_eq!(song_left(&mut m, "b", 180., false), 180.); // (picked by hand, far from the end)
        assert_eq!(song_left(&mut m, "b", 3., false), 3.);
        assert_eq!(song_left(&mut m, "c", 170., false), 0.); // (handed over near the end: pause now)
        assert_eq!(song_left(&mut m, "c", 19., false), 19.);
        assert_eq!(song_left(&mut m, "d", 200., true), 0.); // (handed over in a mix, 19 s before a quiet ending: pause now)
    }
}
