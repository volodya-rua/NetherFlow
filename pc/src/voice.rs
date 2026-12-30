// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// Voice control (the page's listen, voiceAct and voiceDo), its voice pack and "Hey NetherFlow": the header's mic after
// Search; while it listens, what it shows over the screen (.voice-ui: a ring that swells with your voice, then what it
// heard and what it did); what's said done as the app's own presses. Without the voice pack it's Windows' own speech
// recognition (voice/win.rs) — Linux has none: the pack is offered there —; with it, the mic's sound cut into a sentence (voice/mic.rs) and heard by Moonshine on this
// computer (voice/moonshine.rs; the older pack's Whisper, voice/whisper.rs, times plain lyrics where its files are): what's
// said never leaves it. What's said is read as the page reads it
// (voice/said.rs). The tests never hear the real microphone: --mic <file.wav> is heard in its place, and an off-screen
// run without it never listens.
use crate::model::{Repeat, Track};
use crate::pages::{glow, link, shadow};
use crate::screen::Cx;
use crate::ui::{self, fade, lbl, txt, Fam, Th};
use crate::{icons, settings, App, View};
use eframe::egui::epaint::RectShape;
use eframe::egui::{self, pos2, vec2, Align2, Color32, Rect, Sense, Stroke, StrokeKind};
use std::path::{Path, PathBuf};
use std::sync::{mpsc, Arc, OnceLock};
use std::time::Duration;

mod said;
#[cfg(windows)]
mod hey;
#[cfg(not(target_os = "android"))]
mod mic;
#[cfg(not(target_os = "android"))]
mod moonshine;
#[cfg(target_os = "linux")]
mod net;
#[cfg(windows)]
mod whisper;
#[cfg(windows)]
mod win;
// (Android: the phone's own speech recognition — SpeechRecognizer, MainActivity's Listen.kt —, as Windows' own is)
#[cfg(target_os = "android")]
mod win {
    use std::sync::Mutex;
    static ASKED: Mutex<Option<(u64, super::Say)>> = Mutex::new(None);
    pub fn listen(id: u64, _: Vec<String>, wav: String, say: super::Say) {
        if !wav.is_empty() {
            return say(super::Msg::Done(id, String::new(), "no microphone".into())); // (a test's recording: the phone's recogniser hears only its mic)
        }
        *ASKED.lock().unwrap_or_else(|e| e.into_inner()) = Some((id, say));
        crate::android::to_kotlin("listen", "1");
    }
    pub fn stop() {
        let was = ASKED.lock().unwrap_or_else(|e| e.into_inner()).take();
        if let Some((id, say)) = was {
            crate::android::to_kotlin("listen", "0");
            say(super::Msg::Done(id, String::new(), "stopped".into()));
        }
    }
    /// What the phone's recogniser says (android.rs): "ready", "level <0–1>", "heard", "said <words>", "failed <why>".
    pub fn heard(what: &str) {
        let (k, v) = what.split_once(' ').unwrap_or((what, ""));
        let mut a = ASKED.lock().unwrap_or_else(|e| e.into_inner());
        let Some((id, say)) = a.clone() else { return };
        match k {
            "ready" => say(super::Msg::Listening(id)),
            "level" => say(super::Msg::Level(v.parse().unwrap_or(0.))),
            "heard" => say(super::Msg::Heard(id)),
            "said" | "failed" => {
                *a = None;
                let (text, why) = if k == "said" { (v.to_string(), String::new()) } else { (String::new(), v.to_string()) };
                say(super::Msg::Done(id, text, why))
            }
            _ => {}
        }
    }
}
#[cfg(target_os = "android")]
pub use win::heard as android_heard;
// (Linux has no speech recognition of its own: the voice pack, or nothing)
#[cfg(target_os = "linux")]
mod win {
    pub fn listen(id: u64, _: Vec<String>, _: String, say: super::Say) {
        say(super::Msg::Done(id, String::new(), "voice pack".into()))
    }
}
// (a phone's own recognition is all it has: no voice pack)
#[cfg(target_os = "android")]
mod mic {
    pub fn stop() {
        super::win::stop()
    }
    pub fn sentence(id: u64, _: String, _: std::sync::mpsc::Sender<super::Job>, _: Vec<String>, say: super::Say) {
        say(super::Msg::Done(id, String::new(), "voice pack".into()))
    }
}
#[cfg(target_os = "android")]
mod moonshine {
    pub fn start(_: std::path::PathBuf, _: Option<std::path::PathBuf>) -> std::sync::mpsc::Sender<super::Job> {
        std::sync::mpsc::channel().0
    }
}
// ("Hey NetherFlow": Windows alone — its capture filter takes the music out of what the mic hears)
#[cfg(not(windows))]
mod hey {
    use super::{HeyMsg, Job, Msg, Say};
    use std::sync::mpsc::{channel, Sender};
    pub fn start(_: Vec<String>, _: String, _: Sender<Job>, say: Say) -> Sender<HeyMsg> {
        say(Msg::HeyOff("no microphone".into()));
        channel().0
    }
    pub fn chime() {}
}
/// The voice pack can be had here.
const PACK: bool = cfg!(not(target_os = "android"));

/// What a press of this part's does: Act::Voice(..) in a screen's `acts`, done in voice_act.
#[derive(Clone, PartialEq, Debug)]
pub enum Act {
    /// The header's mic.
    Mic,
    /// Listening ended, or what it last said put away: Back, Escape, a press on it.
    Off,
    /// One of its questions answered: the button's value ("": closed, as Esc closes it).
    Answer(String),
    /// Words, as if they were heard (the tests' voicesay).
    Said(String),
    /// The plain lyrics' "time them" hint: Settings › Lyrics timing opened, the row lit.
    LyrHint,
}

/// What its threads say back: sent as `self.tx.send(crate::Msg::Voice(..))` (then `ctx.request_repaint()`), taken in voice_msg.
pub enum Msg {
    /// Which listening: the microphone's open.
    Listening(u64),
    /// The voice's level (0–1), for the ring.
    Level(f32),
    /// Which listening: the sentence is over, being worked out.
    Heard(u64),
    /// It was the microphone set for calls that heard it, or it no longer is (mic.rs).
    Calls(bool),
    /// Which listening: what was said ("": nothing — and why: "stopped", "nothing heard", "no microphone", "denied", "silent",
    /// "language", "voice pack"; a phone's own: "none", "network", "busy", "in use", "service").
    Done(u64, String, String),
    /// A song said: which search, what was searched for, the songs found (twenty at most).
    Found(u64, String, Vec<Track>),
    /// The voice pack on its way: how far.
    Getting(f32),
    Got(Result<(), String>),
    /// Settings › Lyrics timing's files on their way: how far; then there, or not.
    LyrGetting(f32),
    LyrGot(Result<(), String>),
    /// "Hey NetherFlow": listening, or off (why).
    HeyOn,
    HeyOff(String),
    /// Something it heard: the words, whether after the chime, whether Whisper failed on it.
    HeyHeard(String, bool, bool),
}

/// How a thread of this part's says something (each answer wakes the screen).
pub type Say = Arc<dyn Fn(Msg) + Send + Sync>;

/// What Whisper's thread is asked: a sentence (16 kHz), the names it may hold ("wake": listening for "Hey NetherFlow" —
/// anything else given up after a few words); its words back. Or a song (16 kHz) and its plain lyrics' lines: where it
/// hears each start (None: not placed), and how many it placed fairly surely (lyrics/listen.rs).
pub enum Job {
    Ask { pcm: Vec<f32>, names: Vec<String>, wake: bool, reply: mpsc::Sender<Result<String, String>> },
    Lyrics { pcm: Vec<f32>, lines: Vec<String>, reply: mpsc::Sender<Result<(Vec<Option<f32>>, usize), String>> },
}

/// What "Hey NetherFlow"'s thread is told: after the chime (it waits longer for a name), or the mic tapped (it holds off).
pub enum HeyMsg {
    Arm(bool),
    Hold(bool),
}

/// The voice pack: Moonshine, Standard (Tiny) or Sharper (Base) — Windows' own ML runs it, so no ONNX Runtime with it —
/// each file's name, size and SHA-256, from Hugging Face's onnx-community at one fixed version. Kept in the voice folder's
/// "tiny" or "base".
type Pack = (&'static str, &'static str, &'static str, &'static [(&'static str, u64, &'static str)]);
const PACKS: [Pack; 2] = [
    ("Standard", "tiny", "https://huggingface.co/onnx-community/moonshine-tiny-ONNX/resolve/a6da1241cd305dcd64eab1edbd615f2bb9aabb95/", &[
        ("encoder_model_int8.onnx", 7919835, "2981b85cfd6a4647ec37fe139e268cbc2c8a24102bf1fbb70dedeb7964995be8"),
        ("decoder_model_merged_int8.onnx", 20189512, "bd126e9e95c62b2236116f676f80877ddde488599631014149f92196cd8ae3a7"),
        ("tokenizer.json", 3761754, "7b913404bdd039af4756783218af4440bc07fb7d6d8258d677e34f95b3ec416f"),
    ]),
    ("Sharper", "base", "https://huggingface.co/onnx-community/moonshine-base-ONNX/resolve/b1e9b6aae3c3c7298f10c3798393fdf38e8fbbad/", &[
        ("encoder_model_int8.onnx", 20488801, "4edb38db96b52ddee5a3b25d2211bb6394f9a9a2d95f67bce0e8c861da018a4d"),
        ("decoder_model_merged_int8.onnx", 42427261, "45febab0347ffbe1326459e092ae20a2cfda10ca33ab018b3c299247284de61b"),
        ("tokenizer.json", 3761754, "7b913404bdd039af4756783218af4440bc07fb7d6d8258d677e34f95b3ec416f"),
    ]),
];
/// Whisper base.en's files (in the voice folder itself; the older voice pack's, and Settings › Lyrics timing's — from the
/// current app's own pinned address): where they're here, plain lyrics are timed with them.
const LYR: Pack = ("Lyrics timing", "", "https://huggingface.co/onnx-community/whisper-base.en/resolve/51eefc0af78b103839eda9e7e4f4186acc6517fe/", &[
    ("encoder_model_quantized.onnx", 23201320, "6e8001198c490bbae018c0044f630c2915efb826bad957006ce36152d0ab2a10"),
    ("decoder_model_merged_quantized.onnx", 53692803, "dd4761a3f7add26afda3512abff4706920404c2517e85a9f2ff090b0c0987909"),
    ("vocab.json", 999186, "f6bd25a65e4e63ca31360e9fb11c7e4f9a391a78385d640acd814092dd6eee4f"),
    ("merges.txt", 456318, "1ce1664773c50f3e0cc8842619a93edc4624525b728b188a9e0be33b7726adc5"),
    ("generation_config.json", 1556, "3479b1f44a07e41db799e22599222fee5816738036def94a39841cb9cdbb4120"),
]);
const LYR_GET: [&str; 1] = ["Get | 78 MB"]; // (its size, as the page rounds it: checked below)
const GET: [&str; 2] = ["Standard | 32 MB", "Sharper | 67 MB"]; // (their sizes, as the page rounds them: checked below)
const STEP: u64 = 4 << 20; // (asked for 4 MB at a time)

fn pack_mb(p: &Pack) -> u64 {
    (p.3.iter().map(|f| f.1).sum::<u64>() as f64 / 1e6).round() as u64
}

fn pack_here(d: &Path, p: &Pack) -> bool {
    p.3.iter().all(|f| have(&d.join(p.1), f.0, f.1))
}

// one of a pack's files here — its encoder also once rewritten for Windows' ML (moonshine.rs keeps only that copy)
fn have(dir: &Path, name: &str, size: u64) -> bool {
    std::fs::metadata(dir.join(name)).is_ok_and(|m| m.len() == size) || cfg!(windows) && name == "encoder_model_int8.onnx" && dir.join(ENC).is_file()
}
const ENC: &str = "encoder_win.onnx";

/// The commands, given to Whisper first: they count most — a short word comes out as one of them.
const CMDS: [&str; 8] = ["Play", "Pause", "Next song", "Previous", "Louder", "Quieter", "Volume 50", "Shuffle"];
const HINT: &str = "Say a song or an artist, or \"next\", \"pause\", \"louder\"…";

// the header's mic (.nav-ico: stroke 1.5), and nothing — where it's drawn glowing, over the header
static NAV_MIC: icons::Icon = icons::Icon { w: 24., h: 24., sw: 1.5, round: true, parts: &[icons::P::SR(9., 3., 6., 11., 3.), icons::P::S("M5.5 11a6.5 6.5 0 0 0 13 0M12 17.5V21")] };
static BLANK: icons::Icon = icons::Icon { w: 24., h: 24., sw: 1.5, round: true, parts: &[] };

static MIC: OnceLock<String> = OnceLock::new();

/// The tests' --mic: a recording heard in place of the microphone.
pub fn set_mic(wav: Option<String>) {
    if let Some(w) = wav {
        let _ = MIC.set(w);
    }
}

fn mic() -> Option<String> {
    MIC.get().cloned()
}

/// What it remembers while the app runs: App.voice.
#[derive(Default)]
pub struct State {
    seen: bool,          // (used in this run: its line in the tests' log)
    busy: bool,          // (listening: the mic tapped)
    id: u64,             // (that listening: an answer for an earlier one is dropped)
    was: Option<String>, // (the song paused to listen: it carries on, unless what's said plays or stops something)
    over: Option<Over>,
    lv: f32,                                // (the voice's level, as it last came)
    ask: Option<(Dlg, f64)>,                // (one of its questions, open since)
    asked: u64,                             // (a song said: its search, the newest)
    ready: bool,                            // (the voice pack is here)
    undo: Option<&'static str>,             // (a pack switched from while the new one's on its way: back to it if that fails)
    lyr: bool,                              // (the older pack's Whisper is: plain lyrics timed by it)
    getting: Option<f32>,                   // (…or on its way: how far)
    lget: Option<f32>,                      // (Lyrics timing's files on their way: how far)
    hey: bool,                              // ("Hey NetherFlow" is on)
    paused: bool,                           // (…its listening paused by the mic button)
    heyrun: Option<mpsc::Sender<HeyMsg>>,   // (…listening: dropped, it stops and lets the mic go)
    armed: Option<f64>,                     // (after the chime: listening for what you want, till then)
    heywas: Option<String>,                 // (the song paused for it)
    wh: Option<(mpsc::Sender<Job>, f64)>,   // (Moonshine, loaded, and when it was last used: let go 3 minutes after)
    nav: Option<(Rect, f32)>,               // (the mic button's box this frame, when it glows, and how far its name has come in for its icon: voice_at)
}

// what it shows (.voice-ui), and when it goes
struct Over {
    text: String,
    hint: String,
    lv: f32,
    hide: Option<f64>,
}

impl Over {
    fn new(text: &str, hint: &str, hide: Option<f64>) -> Self {
        Over { text: text.into(), hint: hint.into(), lv: 0., hide }
    }
}

// its questions (the page's dialogs): the voice pack or Windows' own, where the words go, "Hey NetherFlow" (asked from
// the mic, or from Settings)
#[derive(Clone, Copy, PartialEq, Debug)]
enum Dlg {
    Offer,
    Note,
    Hey(bool),
    Update,
}

// what was said, done: what it did and whether the song paused to listen carries on — or (a song said) not yet: once
// it's found
enum Did {
    Now(String, bool),
    Later,
}

// one of the library's names: a playlist (its place), a song, an artist
enum What {
    List(usize),
    Song(Track),
    Artist,
}

impl App {
    /// Once, as the app starts: "Hey NetherFlow" as it was left, the voice pack if it's here.
    pub fn voice_start(&mut self) {
        self.voice.hey = cfg!(windows) && self.store.get("netherflow.wake") == "On"; // (a store brought over from Windows: not elsewhere)
        #[cfg(not(target_os = "android"))]
        mic::CALLS.store(self.store.get("netherflow.voicemic") == "calls", std::sync::atomic::Ordering::Relaxed);
        let d = self.pack_dir();
        // (Standard got before Sharper became the one unpicked: still the user's pack, not a missing one)
        if self.store.get("netherflow.voicesize").is_empty() && d.as_ref().is_some_and(|d| pack_here(d, &PACKS[0])) {
            self.store.set("netherflow.voicesize", PACKS[0].1);
        }
        self.voice.ready = d.as_ref().is_some_and(|d| pack_here(d, self.pack()));
        // (its folder here and not all of it: its download broke off, or the app was closed on it — the other pack, still
        // here if this one was to take its place; else the mic offers it once more)
        if !self.voice.ready && d.as_ref().is_some_and(|d| d.join(self.pack().1).is_dir()) {
            match PACKS.iter().find(|p| d.as_ref().is_some_and(|d| pack_here(d, p))) {
                Some(p) => {
                    self.store.set("netherflow.voicesize", p.1);
                    self.voice.ready = true;
                }
                None => self.store.set("netherflow.voiceoffer", ""),
            }
        }
        self.voice.lyr = d.as_ref().is_some_and(|d| LYR.3.iter().all(|f| d.join(f.0).is_file()));
        // (an older voice pack here — the Whisper one, its files not got for Lyrics timing, or a Moonshine one that isn't
        // the pinned one — and not the new: its update asked, once each time the app starts, never got unasked (the
        // page's #voiceUpdate: Legal); Later, and the mic offers the pack once more)
        // (not under the terms' agreement: like the page's !topDialog(), it waits for the next start)
        if self.about_agreed() && update_due(d.as_deref(), self.pack(), self.voice.lyr, self.store.get("netherflow.lyrtime") == "1") {
            self.store.set("netherflow.voiceoffer", "");
            (self.voice.ask, self.voice.seen) = (Some((Dlg::Update, self.t)), true);
        }
        self.wake_sync();
    }

    pub fn voice_act(&mut self, ctx: &egui::Context, a: Act) {
        self.voice.seen = true;
        match a {
            // (with "Hey NetherFlow" on: the button pauses its listening, or starts it again — Legal: off for a while
            // without a trip to Settings)
            Act::Mic if self.voice.hey && self.voice.ready => self.hey_pause(!self.voice.paused),
            Act::Mic => self.listen(),
            Act::Off => {
                self.voice_off();
            }
            Act::Answer(v) => self.answered(&v),
            Act::Said(text) => self.voice_said(text, None),
            Act::LyrHint => {
                self.panel = Some(crate::Panel::Settings);
                let mut acts = Vec::new();
                self.open_found(ctx, &mut acts, "Lyrics timing");
                for a in acts {
                    self.act(ctx, a);
                }
            }
        }
    }

    pub fn voice_msg(&mut self, m: Msg) {
        self.voice.seen = true;
        let (t, id, busy) = (self.t, self.voice.id, self.voice.busy);
        match m {
            Msg::Listening(n) if n == id && busy => {
                if let Some(o) = &mut self.voice.over {
                    o.text = "Listening…".into();
                }
            }
            Msg::Calls(c) => self.store.set("netherflow.voicemic", if c { "calls" } else { "" }),
            Msg::Level(v) => self.voice.lv = v,
            Msg::Heard(n) if n == id && busy => {
                if let Some(o) = &mut self.voice.over {
                    o.hint = "Got it…".into();
                }
            }
            Msg::Done(n, text, why) if n == id && busy => {
                self.voice.busy = false;
                self.hey_send(HeyMsg::Hold(false));
                self.note(format!("voice heard {text:?} | why {why}"));
                let was = self.voice.was.take();
                if !text.trim().is_empty() {
                    return self.voice_said(text, was);
                }
                if why == "stopped" {
                    self.voice.over = None; // (tapped again before anything was said: off, and no more words about it)
                    return self.play_again(was);
                }
                let (big, small) = unheard(&why);
                self.voice.over = Some(Over::new(big, small, Some(t + 2.6)));
                self.play_again(was);
            }
            // (a song said, found: its best match plays, the songs found with it after; the player says the search it
            // came from)
            Msg::Found(n, what, list) if n == self.voice.asked => {
                self.note(format!("voice found {what:?} | songs {}", list.len()));
                let was = self.voice.was.take();
                match self.pl.play_list(&list, 0) {
                    Some(s) => {
                        (self.finder.picked, self.from) = (what.clone(), Some(View::Search));
                        self.start(s, 0.);
                        self.voice_did(format!("Playing {what}"), None);
                    }
                    None => {
                        let why = if crate::net::offline() { "Couldn't search: no internet".into() } else { format!("Nothing found for \"{what}\"") };
                        if self.voice.over.is_none() {
                            self.say(&why); // (asked from a car or by an assistant: no box of voice's to say it in)
                        }
                        self.voice_did(why, was)
                    }
                }
            }
            Msg::Getting(f) if self.voice.getting.is_some() => self.voice.getting = Some(f.max(0.001)),
            Msg::Got(r) => {
                self.voice.getting = None;
                match r {
                    Ok(()) => {
                        self.note("voice pack ready".into());
                        (self.voice.ready, self.voice.wh, self.voice.undo) = (true, None, None); // (a recognizer started before it came: let go)
                        // (Whisper's files still here time lyrics from now on: never taken for an older pack again)
                        if self.voice.lyr {
                            self.store.set("netherflow.lyrtime", "1");
                        }
                        // (the other pack let go: not both on disk)
                        if let Some(d) = self.pack_dir() {
                            pack_drop(d, Some(self.pack().1));
                        }
                        self.wake_sync();
                        self.say(if self.voice.hey { "The voice pack is ready: say \"Hey NetherFlow\"" } else { "The voice pack is ready: tap the mic and say a song" });
                    }
                    Err(e) => {
                        self.note(format!("voice pack failed | {e}"));
                        // (a switch that failed: the pack still here is the one again)
                        if let Some(u) = self.voice.undo.take() {
                            self.store.set("netherflow.voicesize", u);
                            self.voice.ready = self.pack_dir().is_some_and(|d| pack_here(&d, self.pack()));
                            self.wake_sync();
                        }
                        self.store.set("netherflow.voiceoffer", ""); // (the mic offers it once more)
                        self.say_for("Couldn't get the voice pack: check the internet and try again", 6.);
                    }
                }
            }
            Msg::LyrGetting(f) if self.voice.lget.is_some() => self.voice.lget = Some(f.max(0.001)),
            Msg::LyrGot(r) => {
                self.voice.lget = None;
                match r {
                    Ok(()) => {
                        self.note("lyrics timing ready".into());
                        self.store.set("netherflow.lyrtime", "1"); // (got for timing: not an older voice pack to update)
                        (self.voice.lyr, self.voice.wh, self.voice.heyrun) = (true, None, None); // (the recognizer started again with Whisper beside it — Hey's copy too)
                        self.wake_sync();
                        self.say("Lyrics timing is ready: plain lyrics now follow the song");
                    }
                    Err(e) => {
                        self.note(format!("lyrics timing failed | {e}"));
                        self.say_for("Couldn't get lyrics timing: check the internet and try again", 6.);
                    }
                }
            }
            Msg::HeyOn => self.note("voice hey on".into()),
            Msg::HeyOff(why) if self.voice.heyrun.is_some() => {
                self.note(format!("voice hey off | {why}"));
                self.wake_disarm(true);
                (self.voice.heyrun, self.voice.hey) = (None, false);
                self.store.set("netherflow.wake", "");
                // (the page's words: none found, else not allowed — a mic that gives nothing at all, "silent", is what
                // Windows' privacy setting gives an app it keeps the mic from)
                self.say_for(if why == "no microphone" { "Hey NetherFlow is off: no microphone found" } else { "Hey NetherFlow is off: allow the mic in Windows Settings › Privacy" }, 7.);
            }
            Msg::HeyHeard(text, armed, failed) if self.voice.heyrun.is_some() => {
                self.note(format!("voice hey heard {text:?} | armed {armed} | failed {failed}"));
                if !failed {
                    self.wake_act(said::wh_clean(&text), armed);
                }
            }
            _ => {}
        }
    }

    /// A song starts (a file's or a found one's), from `at` seconds into it.
    pub fn voice_song(&mut self, _t: &Track, _at: f64) {}

    /// A Settings row of this part's (settings.rs, ROWS): its choice in force. None: not one of its rows, or not
    /// built — the row stays dim and says "not built yet".
    pub fn voice_row(&self, label: &str) -> Option<String> {
        match label {
            "Voice pack" if PACK => Some(if self.voice.ready { self.pack().0.into() } else { String::new() }),
            "Hey NetherFlow" if cfg!(windows) => Some(if self.voice.hey { "On" } else { "Off" }.into()),
            "Lyrics timing" if cfg!(windows) => Some(String::new()), // (what it offers is what it does: none of it "chosen")
            _ => None,
        }
    }

    /// A choice pressed on one of its rows: done and kept (false: not one of its rows).
    pub fn voice_set(&mut self, _ctx: &egui::Context, label: &str, v: &str) -> bool {
        match label {
            "Voice pack" if PACK => {
                self.voice.seen = true;
                if self.voice.getting.is_none() {
                    if v == "Remove" {
                        self.pack_remove();
                    } else if let Some(p) = PACKS.iter().find(|p| v.starts_with(p.0)) {
                        // (Standard or Sharper: the other let go, this one got if it isn't here)
                        if self.pack().1 != p.1 {
                            let was = self.voice.ready.then_some(self.pack().1);
                            self.store.set("netherflow.voicesize", p.1);
                            self.voice.wh = None;
                            self.voice.ready = self.pack_dir().is_some_and(|d| pack_here(&d, p));
                            self.voice.undo = was.filter(|_| !self.voice.ready);
                            self.voice.heyrun = None;
                            self.wake_sync();
                        }
                        self.pack_get();
                    }
                }
                true
            }
            "Hey NetherFlow" if cfg!(windows) => {
                self.voice.seen = true;
                self.set_wake(v == "On", false);
                true
            }
            "Lyrics timing" if cfg!(windows) => {
                self.voice.seen = true;
                match v {
                    _ if self.voice.lget.is_some() => {}
                    "Remove" => self.lyr_remove(),
                    _ => self.lyr_get(),
                }
                true
            }
            _ => false,
        }
    }

    /// Settings' Voice pack row: what it offers as it stands — Get, how far it's got, Remove (the page's voiceRow).
    pub fn voice_rows(&self, rows: &mut [settings::Row]) {
        if let Some(r) = rows.iter_mut().find(|r| r.label == "Voice pack" && r.live) {
            r.kind = settings::Kind::Seg(match self.voice.getting {
                Some(f) => getting((100. * f).round() as usize),
                None if self.voice.ready => &["Standard", "Sharper", "Remove"],
                None => &GET,
            });
        }
        if let Some(r) = rows.iter_mut().find(|r| r.label == "Lyrics timing" && r.live) {
            r.kind = settings::Kind::Seg(match self.voice.lget {
                Some(f) => getting((100. * f).round() as usize),
                None if self.voice.lyr => &["Remove"],
                None => &LYR_GET,
            });
        }
    }

    /// Plain lyrics shown untimed where they could be timed by listening, but Lyrics timing's files aren't here: the
    /// sheet's head says so, and leads to its row (lyrics.rs).
    pub fn lyr_hint(&self) -> bool {
        cfg!(windows) && !self.voice.lyr
    }

    /// The tests' --do names of this part's (`name:arg`): the press each stands for. None: not one of them.
    pub fn voice_named(&self, name: &str, arg: &str) -> Option<Act> {
        match name {
            "voice" => Some(Act::Mic),
            "voiceoff" => Some(Act::Off),
            "voiceanswer" => Some(Act::Answer(arg.into())),
            "voicesay" => Some(Act::Said(arg.into())),
            "lyrhint" => Some(Act::LyrHint),
            _ => None,
        }
    }

    /// Its lines in the tests' log, written after each --do step (smoke runs look for them).
    pub fn voice_log(&self) -> Vec<String> {
        let v = &self.voice;
        if !v.seen {
            return Vec::new();
        }
        let over = v.over.as_ref().map_or("-".into(), |o| format!("{} · {}", o.text, o.hint));
        let pack = match v.getting {
            Some(f) => format!("getting {:.0}%", 100. * f),
            None => if v.ready { "ready" } else { "-" }.into(),
        };
        let hey = format!("{}{}{}", if v.hey { "on" } else { "off" }, if v.paused { " paused" } else { "" }, if v.heyrun.is_some() { " listening" } else { "" });
        vec![format!("   voice busy {} | over {over} | ask {} | pack {pack} | hey {hey} | armed {}", v.busy, v.ask.map_or("-".into(), |a| format!("{:?}", a.0)), v.armed.is_some())]
    }

    /// Every frame, after the threads' messages are taken and before anything is drawn (keep it quick: never wait here).
    pub fn voice_tick(&mut self, _ctx: &egui::Context) {
        let t = self.t;
        if self.voice.over.as_ref().is_some_and(|o| o.hide.is_some_and(|h| t >= h)) {
            self.voice.over = None;
        }
        // (nothing said in 7 s after the chime)
        if self.voice.armed.is_some_and(|u| t >= u) {
            self.wake_disarm(true);
            if let Some(o) = &mut self.voice.over {
                *o = Over::new("Didn't catch that", "Say \"Hey NetherFlow\" again", Some(t + 2.));
            }
        }
        // (Whisper let go 3 minutes after it was last used — kept while "Hey NetherFlow" listens, so it answers at once)
        let listening = self.voice.heyrun.is_some();
        if let Some(w) = self.voice.wh.as_mut().filter(|_| listening) {
            w.1 = t;
        }
        if self.voice.wh.as_ref().is_some_and(|w| t - w.1 > 180.) {
            self.voice.wh = None;
        }
        self.lyrics_words(); // (…and the words of timed ones: lyrics/words.rs)
        self.lyrics_listen(); // (the song playing's plain lyrics, timed by the voice pack's Whisper: lyrics/listen.rs)
    }

    /// The mic's shown: Settings › Mic button On — or Hey NetherFlow on, its glow and pause being the button's —, where
    /// there's speech recognition (the header; on a phone its top line and Search).
    pub fn voice_mic(&self) -> bool {
        !crate::phone::DEAF.load(std::sync::atomic::Ordering::Relaxed) && (self.store.get("netherflow.micbtn") == "On" || self.voice.hey)
    }

    /// The header's buttons with the mic after Search (the page's #voiceBtn), where there's speech recognition: the row
    /// one button longer, the others where they were (its place given as the header lays them out: voice_at). (Any
    /// number of buttons: another part may add one.)
    #[allow(clippy::type_complexity)]
    pub fn voice_nav<'a, const N: usize>(&mut self, nav: [(&'a str, &'static icons::Icon, f32, &'a str, crate::Act); N]) -> Vec<(&'a str, &'static icons::Icon, f32, &'a str, crate::Act)> {
        let mut v = nav.to_vec();
        // (only with Settings › Mic button On — or Hey NetherFlow on, its glow and pause being the button's —; else the
        // others close up: Search back in its place)
        if !self.voice_mic() {
            return v;
        }
        // (listening for "Hey NetherFlow": it glows — drawn over the header in voice_over, unless something's open over it)
        let awake = self.voice.heyrun.is_some();
        let lit = awake && self.ask.is_none() && self.menu.is_none() && self.voice.ask.is_none() && !self.driving();
        if lit {
            self.voice.nav = Some((Rect::NOTHING, 0.)); // (where: voice_at, as the header places it)
        }
        // (the page's #voiceBtn title: what it's doing — its name stays "Voice: say a song, or what to do", screen.rs)
        let name = if awake {
            "Listening for \"Hey NetherFlow\": click to pause"
        } else if self.voice.hey && self.voice.ready {
            "Not listening for \"Hey NetherFlow\": click to listen again"
        } else {
            "Voice"
        };
        v.insert(1, ("nav-voice", if lit { &BLANK } else { &NAV_MIC }, 19., name, crate::Act::Voice(Act::Mic)));
        v
    }

    /// The mic button's place as the header lays it out (screen.rs): `b` its box, `n` how far its name has come in for
    /// its icon (Settings › Top buttons) — where it glows, while it does. Whether it does: its face drawn with its glow,
    /// not by the header.
    pub fn voice_at(&mut self, b: Rect, n: f32) -> bool {
        if let Some(at) = &mut self.voice.nav {
            *at = (b, n);
            return true;
        }
        false
    }

    /// Drawn over the screen after the edges, before voice_over: the mic glowing — the header's button, not something
    /// opened over it, so not in the layer voice_over's views grow in and go away in (screen.rs, smooth.rs).
    pub fn voice_glow(&mut self, c: &Cx) {
        // the mic, listening for "Hey NetherFlow": in the mood's colour, its glow coming and going (.nav-ico.awake: a
        // drop shadow 1 px, then 7, then 1 again, over 2.8 s) — under its name as wide as it, where it has its name
        // ponytail: a soft oval behind the icon, not a shadow of its own strokes; a blurred copy of them if it shows
        if let Some((b, n)) = self.voice.nav.take().filter(|v| v.0.is_positive()) {
            let k = 0.5 - 0.5 * (self.t / 2.8 * std::f64::consts::TAU).cos() as f32;
            let blur = 1. + 6. * k;
            glow(&c.p, b.center(), 5. + blur + (b.width() - 36.) * 0.5, 7. + blur, fade(c.th.a, 0.12 + 0.3 * k));
            crate::screen::nav_face(&c.p, &mut self.icons, &NAV_MIC, 19., crate::screen::nav_word("nav-voice", false), b, n, c.th.a);
        }
    }

    // a question's words (the page's dialogs): its kicker, its words, the part of them in bold, its two buttons (words, value, kind)
    fn voice_dlg(&self, d: Dlg) -> (&'static str, String, String, [(&'static str, &'static str, u8); 2]) {
        let mb = format!("{} MB", pack_mb(self.pack()));
        // (its buttons: 0 a link, 1 a pill, 2 a ghost one)
        match d {
            Dlg::Offer if cfg!(target_os = "linux") => ("Voice control", format!("On Linux, voice control needs the voice pack: it hears English, on this computer alone. About {mb}, from Hugging Face."), mb.clone(), [("Not now", "no", 0), ("Get the voice pack", "get", 1)]),
            Dlg::Offer => ("Voice control", format!("The voice pack gets names right and keeps your voice on this computer. About {mb}."), mb.clone(), [("Use Windows'", "win", 0), ("Get the voice pack", "get", 1)]),
            Dlg::Note if cfg!(target_os = "android") => ("Voice control", "Your phone's speech recognition hears you, maybe online. NetherFlow keeps no recording.".into(), String::new(), [("Not now", "no", 0), ("Continue", "ok", 1)]),
            Dlg::Note => ("Voice control", "Windows' speech recognition hears you, maybe online. NetherFlow keeps no recording.".into(), String::new(), [("Not now", "no", 0), ("Continue", "ok", 1)]),
            // (both alike, the keys on Later: Legal)
            Dlg::Update => ("Voice pack", format!("A {mb} update: quicker, and hears you better."), mb.clone(), [("Later", "later", 2), ("Update now", "update", 2)]),
            // (both alike: Legal — never turned on by a stray press)
            Dlg::Hey(_) => ("Turn on Hey NetherFlow?", "The mic stays on while NetherFlow is open, even minimized. It listens for its name on this computer; nothing is kept or sent. Let people near you know.".into(), String::new(), [("Not now", "no", 2), ("Turn it on", "on", 2)]),
        }
    }

    /// "Hey NetherFlow" is listening (its echo cancelling wants the speakers' sound running: mood.rs).
    pub(crate) fn voice_hears(&self) -> bool {
        self.voice.heyrun.is_some()
    }

    /// Listening, or working out what it heard.
    pub(crate) fn voice_busy(&self) -> bool {
        self.voice.busy
    }

    /// What the phone's sheet shows: what's being heard (its words, its hint), and a question open, with its words.
    pub(crate) fn voice_phone(&self) -> (Option<(String, String)>, Option<(&'static str, String, [(&'static str, &'static str, u8); 2])>) {
        let ask = self.voice.ask.map(|(d, _)| {
            let (k, w, _, b) = self.voice_dlg(d);
            (k, w, b)
        });
        (self.voice.over.as_ref().map(|o| (o.text.clone(), o.hint.clone())), ask)
    }

    /// Drawn over the screen after the edges: what voice control shows while it listens, its questions.
    pub fn voice_over(&mut self, ui: &mut egui::Ui, c: &Cx, acts: &mut Vec<crate::Act>) {
        let (ctx, th, w, h) = (c.ctx.clone(), c.th, c.w, c.h);
        if let Some(o) = &mut self.voice.over {
            o.lv += (self.voice.lv - o.lv) * (c.dt / 0.08).min(1.); // (its ring eased, as the page's .08 s)
            let on = self.voice.busy || self.voice.armed.is_some();
            if over_ui(ui, &c.p, &th, w, h, o) || on && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
                acts.push(crate::Act::Voice(Act::Off)); // (a press on it, or Escape while it listens)
            }
        }
        let Some((d, _)) = self.voice.ask else { return };
        // a question (.consent.name-prompt): it comes in as one layer (smooth.rs); Esc closes it; nothing under it takes a
        // press or a key
        self.about_face(&ctx); // (its words' face, the system's: about.rs)
        let p = c.p.clone();
        let esc = ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
        if esc {
            acts.push(crate::Act::Voice(Act::Answer(String::new())));
        }
        // (the page's modal dialog: the keys go in with it, to its first button — the safe one, Legal's — and nothing
        // behind takes them or a Tab)
        let ui = &mut self.kbd_modal(ui, "voice-ask");
        p.rect_filled(c.s, 0., fade(th.bg, 0.82));
        ui.interact(c.s, egui::Id::unique("voice-ask-behind"), Sense::CLICK | Sense::DRAG);
        let (kicker, words, bold, buttons) = self.voice_dlg(d);
        // the box: 560 wide at most, its 1 px border and 28 in from it, 8 % of the window from its top (its kicker, its
        // words, 22, its buttons)
        let bw = (w - 32.).min(560.);
        let pg = para(&p, &words, &bold, th.ink(0.76), bw - 58.);
        let row = if matches!(d, Dlg::Hey(_) | Dlg::Update) { 36.8 } else { 38.8 };
        let r = Rect::from_min_size(pos2((w - bw) * 0.5, (0.08 * h).max(14.)), vec2(bw, 58. + 16.8 + pg.size().y + 22. + row));
        if !crate::themes::look::frost(c, &p, r, 22., 1.) {
            shadow(&p, r, 22., 40., 120., 0.7);
            p.rect_filled(r, 22., th.bg);
            p.rect_stroke(r, 22., Stroke::new(1., th.hair()), StrokeKind::Inside);
        }
        let (x0, y) = (r.left() + 29., r.top() + 29.);
        let kick = lbl(kicker, th.a);
        kick.paint(&p, pos2(x0, y + 8.4), Align2::LEFT_CENTER);
        p.galley(pos2(x0, y + 16.8), pg.clone(), th.ink(0.76));
        // its buttons, from the right, 24 apart (placed from the right; made from the left, the order Tab goes)
        let cy = y + 16.8 + pg.size().y + 22. + row * 0.5;
        let widths: Vec<f32> = buttons.iter().map(|(words, _, kind)| if *kind == 0 { lbl(words, th.ink).width(&p) } else { lbl(words, th.bg).w(500.).width(&p) + if *kind == 2 { 32. } else { 40. } }).collect(); // (pill's widths)
        for ((words, v, kind), right) in buttons.iter().zip(ui::from_right(&widths, r.right() - 29., 24.)) {
            let id = format!("voice-ask-{v}");
            let pressed = if *kind == 0 { link(ui, &p, &id, pos2(right - lbl(words, th.ink).width(&p), cy), words, th.ink).clicked() } else { pill(ui, &p, &th, &id, right, cy, words, *kind == 2).1 };
            if pressed {
                acts.push(crate::Act::Voice(Act::Answer(v.to_string())));
            }
        }
        // (what's left of the keys is no one's behind it)
        ctx.input_mut(|i| i.events.retain(|e| !matches!(e, egui::Event::Key { .. } | egui::Event::Text(_))));
    }

    // ---------- listening ----------

    // the mic tapped (the page's listen): the first time, what it asks; then one sentence heard
    fn listen(&mut self) {
        if self.voice.busy {
            // (tapped again: a phone's is off, there and then; a computer's hears what's been said so far, if anything has)
            if cfg!(target_os = "android") {
                self.voice_off();
            }
            return mic::stop();
        }
        if self.voice.ask.is_some() {
            return;
        }
        let (t, pack) = (self.t, self.voice.ready);
        // (the computer: the voice pack, or Windows' own, once — on Linux, which has none, till the pack's here)
        if PACK && !pack && (cfg!(target_os = "linux") || self.voice.getting.is_none() && self.store.get("netherflow.voiceoffer").is_empty()) {
            if let Some(f) = self.voice.getting {
                return self.say(format!("The voice pack is on its way: {:.0}%", 100. * f));
            }
            return self.voice.ask = Some((Dlg::Offer, t));
        }
        // (the computer, once: hands free offered, with its own consent — the mic is where it was looked for, not Settings)
        if cfg!(windows) && pack && !self.voice.hey && self.store.get("netherflow.heyasked").is_empty() {
            self.store.set("netherflow.heyasked", "1");
            return self.set_wake(true, true);
        }
        // (the first time: where the words go — the voice pack's never go anywhere)
        if !pack && self.store.get("netherflow.voicenote").is_empty() {
            return self.voice.ask = Some((Dlg::Note, t));
        }
        self.voice.busy = true;
        self.voice.id += 1;
        self.voice.asked += 1; // (a song said before and still looked for: not played over what's said now)
        let id = self.voice.id;
        self.hey_send(HeyMsg::Hold(true));
        self.voice.lv = 0.;
        self.voice.over = Some(Over::new(if cfg!(target_os = "android") { "Listening…" } else { "Getting ready…" }, HINT, None));
        self.voice.was = self.now_playing().or(self.voice.was.take());
        self.pause_now(); // (so it hears you, not the song: out of the way at once, not with a pause's long fade)
        self.eng.hush();
        let say = self.sayer();
        // (an off-screen run — the tests' — never hears the microphone: only a recording given with --mic)
        let Some(wav) = mic().or_else(|| (!self.o.offscreen).then(String::new)) else {
            return say(Msg::Done(id, String::new(), "no microphone".into()));
        };
        let names: Vec<String> = self.voice_names().into_iter().map(|n| n.0).collect();
        if !pack {
            return win::listen(id, names, wav, say);
        }
        match self.whisper() {
            Some(wh) => mic::sentence(id, wav, wh, CMDS.iter().map(|s| s.to_string()).chain(names).collect(), say),
            None => say(Msg::Done(id, String::new(), "voice pack".into())),
        }
    }

    /// Listening ended where it is, or what it last said put away, at once, whatever its threads are at: the song paused to
    /// listen carries on, a song said and still looked for isn't played. Its question: closed. False: nothing of it was there.
    pub fn voice_off(&mut self) -> bool {
        if self.voice.ask.is_some() {
            self.answered("");
            return true;
        }
        if !self.voice.busy && self.voice.over.is_none() {
            return false;
        }
        self.note("voice off".into());
        if std::mem::take(&mut self.voice.busy) {
            self.voice.id += 1; // (its answer, should one still come: dropped)
            mic::stop();
            self.hey_send(HeyMsg::Hold(false));
        }
        self.voice.asked += 1;
        self.voice.over = None;
        self.wake_disarm(true);
        let was = self.voice.was.take();
        self.play_again(was);
        true
    }

    // its questions, answered
    fn answered(&mut self, v: &str) {
        let Some((d, _)) = self.voice.ask.take() else { return };
        self.note(format!("voice answer {d:?} {v:?}"));
        match (d, v) {
            (Dlg::Offer, "win" | "get") => {
                self.store.set("netherflow.voiceoffer", "1");
                if v == "get" {
                    self.pack_get();
                } else {
                    self.listen();
                }
            }
            (Dlg::Note, "ok") => {
                self.store.set("netherflow.voicenote", "1");
                self.listen();
            }
            (Dlg::Hey(mic), "on") => {
                self.store.set("netherflow.heyok", "1");
                self.wake_on(true, mic);
            }
            (Dlg::Hey(true), _) => self.listen(), // (not now: the mic listens all the same)
            (Dlg::Update, "update") => self.pack_get(), // (the Whisper files stay while they time lyrics)
            _ => {}
        }
    }

    // what was heard, shown and done (the page's voiceAct); the song paused to listen carries on if what was said
    // doesn't play or stop anything
    fn voice_said(&mut self, text: String, was: Option<String>) {
        self.voice.over = Some(Over::new(&text, "", None));
        match self.voice_do(&text) {
            Did::Now(say, resume) => self.voice_did(say, was.filter(|_| resume)),
            Did::Later => self.voice.was = was, // (a song said: what it did, once it's found — or none is)
        }
    }

    fn voice_did(&mut self, say: String, was: Option<String>) {
        self.note(format!("voice did {say:?}"));
        let t = self.t;
        if let Some(o) = &mut self.voice.over {
            (o.hint, o.hide) = (say, Some(t + 2.4));
        }
        self.play_again(was);
    }

    // what was said, done as the app's own presses (the page's voiceDo)
    fn voice_do(&mut self, text: &str) -> Did {
        use said::Cmd;
        let ctx = self.ctx.clone();
        let now = |s: &str, resume: bool| Did::Now(s.to_string(), resume);
        let lists: Vec<String> = self.lib.playlists.iter().map(|p| p.name.clone()).collect();
        let cur = self.pl.current.clone();
        match said::parse(text, self.voice.hey, &lists) {
            Cmd::Nothing => now("", true),
            Cmd::StopListening => {
                self.voice.paused = true;
                self.wake_sync();
                now("Not listening till you click the mic", true)
            }
            Cmd::Next => {
                self.act(&ctx, crate::Act::Next);
                now("Next song", false)
            }
            Cmd::Prev => {
                self.act(&ctx, crate::Act::Prev);
                now("Previous song", false)
            }
            // (paused already, if it was listening with the mic tapped; not with "Hey NetherFlow, pause")
            Cmd::Pause => {
                self.pause_now();
                self.radio_act(&ctx, crate::radio::Act::Stay); // (one waited for doesn't start by itself either)
                now("Paused", false)
            }
            Cmd::Play => {
                self.car_play();
                now("Playing", true)
            }
            Cmd::Louder => {
                self.set_volume(crate::volume::strength((crate::volume::shown(self.vol) + 15.).min(100.)), self.muted);
                self.vol_said()
            }
            Cmd::Quieter => {
                self.set_volume(crate::volume::strength((crate::volume::shown(self.vol) - 15.).max(5.)), self.muted);
                self.vol_said()
            }
            Cmd::Volume(n) => {
                self.set_volume(crate::volume::strength(n as f32), false); // (the number said: the one the slider shows)
                self.vol_said()
            }
            Cmd::TooLoud => now("Say a volume from 0 to 100", true),
            Cmd::Mute => {
                self.set_volume(self.vol, true);
                now("Muted", true)
            }
            Cmd::Unmute => {
                self.set_volume(self.vol, false);
                self.vol_said()
            }
            c @ (Cmd::ShuffleOn | Cmd::ShuffleOff) => {
                let on = c == Cmd::ShuffleOn;
                self.radio_shuffle(on);
                self.store.set("netherflow.shuffle", if on { "On" } else { "" });
                now(if on { "Shuffle on" } else { "Shuffle off" }, true)
            }
            c @ (Cmd::RepeatOne | Cmd::RepeatOff) => {
                let one = c == Cmd::RepeatOne;
                self.pl.repeat = if one { Repeat::One } else { Repeat::Off };
                self.radio_look();
                self.store.set("netherflow.repeat", self.pl.repeat.name());
                now(if one { "Repeating this song" } else { "Repeat off" }, true)
            }
            Cmd::Like => match cur {
                Some(c) => {
                    if !self.lib.is_liked(&c.id) {
                        self.act(&ctx, crate::Act::LikeOf(c));
                    }
                    now("Added to Liked songs", true)
                }
                None => now("Nothing playing", true),
            },
            Cmd::WhatsPlaying => Did::Now(cur.map_or("Nothing playing".into(), |c| format!("{} | {}", c.title, c.artist)), true),
            Cmd::Sing => {
                self.act(&ctx, crate::Act::Sing(crate::sing::Act::Set(true))); // (sing.rs)
                now("Sing on", true)
            }
            Cmd::Radio => match cur {
                Some(c) => {
                    self.act(&ctx, crate::Act::Radio(crate::radio::Act::Start(c)));
                    now("Songs like this one", false)
                }
                None => now("Nothing playing", true),
            },
            Cmd::Liked => self.play_these(self.lib.liked.clone(), "Your liked songs"),
            Cmd::Downloads => self.play_these(self.saved_list(), "Your downloads"),
            Cmd::Playlist(i) => self.play_list_at(i),
            Cmd::Song(q) if q.is_empty() => now("Didn't catch a song", true),
            // (a name of the library's, heard nearly right: a playlist of yours, a song of yours — that one, then
            // Autoplay — or an artist you play, searched by their name as it's spelt; else searched as it was said)
            Cmd::Song(q) => {
                let names = self.voice_names();
                let hit = said::voice_name(&q, &names.iter().map(|n| n.0.clone()).collect::<Vec<_>>()).map(|i| &names[i]);
                match hit {
                    Some((_, What::List(i))) => self.play_list_at(*i),
                    Some((_, What::Song(s))) => self.play_these(vec![s.clone()], &format!("Playing {}", s.title)),
                    _ => {
                        self.voice_search(hit.map_or(q, |h| h.0.clone()));
                        Did::Later
                    }
                }
            }
        }
    }

    fn vol_said(&self) -> Did {
        Did::Now(format!("Volume {}", crate::volume::pct(self.vol)), true)
    }

    // a list played from its first song (nothing in it: said so)
    fn play_these(&mut self, list: Vec<Track>, say: &str) -> Did {
        let Some(s) = self.pl.play_list(&list, 0) else { return Did::Now("Nothing there yet".into(), true) };
        self.from = None;
        self.start(s, 0.);
        Did::Now(say.to_string(), false)
    }

    fn play_list_at(&mut self, i: usize) -> Did {
        let p = &self.lib.playlists[i];
        let (list, say) = (p.tracks.clone(), format!("Playing {}", p.name));
        self.play_these(list, &say)
    }

    /// A car's ask (Android Auto: Car.kt, android.rs): "id <[list, place, song]>" a song from the library it was shown —
    /// its list played from it, found where it is now —, "search <words>" one asked for by voice, "play" alone.
    #[cfg(target_os = "android")]
    pub fn car_ask(&mut self, ask: &str) {
        let (what, text) = ask.split_once(' ').unwrap_or((ask, ""));
        if what == "id" {
            let v: serde_json::Value = serde_json::from_str(text).unwrap_or_default();
            let (list, at, id) = (v[0].as_str().unwrap_or(""), v[1].as_u64().unwrap_or(0) as usize, v[2].as_str().unwrap_or(""));
            let songs = match list {
                "liked" => self.lib.liked.clone(),
                "recent" => self.lib.recent.clone(),
                l => self.lib.playlists.iter().find(|p| l.strip_prefix("pl:") == Some(p.id.as_str())).map(|p| p.tracks.clone()).unwrap_or_default(),
            };
            let i = songs.iter().position(|t| t.id == id).unwrap_or(at.min(songs.len().saturating_sub(1)));
            if let Some(s) = self.pl.play_list(&songs, i) {
                self.from = None;
                self.start(s, 0.);
            }
        } else if text.trim().is_empty() {
            self.car_play();
        } else if !self.about_agreed() {
            self.say("Agree to the terms first"); // (on the phone: what's said is searched for)
        } else {
            self.voice_do(&format!("play {}", text.trim()));
        }
    }

    // "play" alone (the page's carPlay('play')): the song there carries on — the last one too — else your liked songs
    fn car_play(&mut self) {
        if self.pl.current.is_some() {
            if !self.playing {
                let ctx = self.ctx.clone();
                self.act(&ctx, crate::Act::Toggle);
            }
        } else if let Some(s) = self.pl.play_list(&self.lib.liked.clone(), 0) {
            self.from = None;
            self.start(s, 0.);
        }
    }

    // a song or an artist said: searched as Search searches the catalogue's songs (the page's searchSongs), on a thread
    fn voice_search(&mut self, what: String) {
        self.voice.asked += 1;
        let (n, say) = (self.voice.asked, self.sayer());
        self.note(format!("voice search {what:?}"));
        std::thread::spawn(move || {
            let found = crate::search::search_songs(&what, &std::sync::atomic::AtomicBool::new(false)).0;
            say(Msg::Found(n, what, found.into_iter().take(20).collect()));
        });
    }

    // the library's names, to help it hear them (the page's voiceNames): your playlists, then the artists and songs you
    // play — liked, and your 400 most played (stats.rs)
    fn voice_names(&self) -> Vec<(String, What)> {
        let (mut out, mut seen) = (Vec::new(), std::collections::HashSet::new());
        let mut add = |x: &str, it: What| {
            let x = crate::search::clean(x);
            let x = x.trim();
            if !x.is_empty() && x.chars().count() <= 60 && seen.insert(x.to_lowercase()) {
                out.push((x.to_string(), it));
            }
        };
        for (i, p) in self.lib.playlists.iter().enumerate() {
            add(&p.name, What::List(i));
        }
        let all = self.stats_for("all");
        let top = &all.songs;
        let mine: Vec<&Track> = self.lib.liked.iter().chain(top.iter().take(400).map(|s| &s.0)).collect();
        for s in &mine {
            for a in said::artists(&s.artist) {
                add(a, What::Artist);
            }
        }
        for s in &mine {
            add(&s.title, What::Song((*s).clone()));
        }
        out.truncate(1500);
        out
    }

    fn now_playing(&self) -> Option<String> {
        self.pl.current.as_ref().filter(|_| self.playing && self.resume.is_none()).map(|c| c.id.clone())
    }

    fn pause_now(&mut self) {
        if self.playing && self.resume.is_none() {
            let ctx = self.ctx.clone();
            self.act(&ctx, crate::Act::Toggle);
        }
    }

    // the song paused to listen, carried on — if it's still the one, and still paused
    fn play_again(&mut self, was: Option<String>) {
        if was.is_some() && was.as_deref() == self.pl.current.as_ref().map(|c| c.id.as_str()) && !self.playing && self.resume.is_none() {
            let ctx = self.ctx.clone();
            self.act(&ctx, crate::Act::Toggle);
        }
    }

    fn sayer(&self) -> Say {
        let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
        Arc::new(move |m| {
            let _ = tx.send(crate::Msg::Voice(m));
            ctx.request_repaint();
        })
    }

    fn say_for(&mut self, s: &str, secs: f64) {
        self.toast = Some((s.to_string(), self.t, self.t + secs));
    }

    // ---------- the voice pack ----------

    fn pack_dir(&self) -> Option<PathBuf> {
        self.store.dir().map(|d| d.join("voice"))
    }

    // the pack picked: Standard unless Sharper was
    fn pack(&self) -> &'static Pack {
        PACKS.iter().find(|p| p.1 == self.store.get("netherflow.voicesize")).unwrap_or(&PACKS[1]) // (Sharper unless Standard was picked: the user's word, 20 Dec — Standard heard about half of the tests right)
    }

    /// The older pack's Whisper is here (Windows only: its ML runs it) — lyrics/listen.rs times plain lyrics with it.
    pub fn voice_pack(&self) -> bool {
        cfg!(windows) && self.voice.lyr
    }

    /// The voice pack's recognizer, started when it's first wanted (its files read in while you speak) — a song's lyrics
    /// sent to it go on to Whisper, where its files are (lyrics/listen.rs)
    pub fn whisper(&mut self) -> Option<mpsc::Sender<Job>> {
        let dir = self.pack_dir()?;
        let (t, sub, lyr) = (self.t, self.pack().1, self.voice.lyr.then(|| dir.clone()));
        let w = self.voice.wh.get_or_insert_with(|| (moonshine::start(dir.join(sub), lyr), t));
        w.1 = t;
        Some(w.0.clone())
    }

    fn pack_get(&mut self) {
        if self.voice.getting.is_some() || self.voice.ready {
            return;
        }
        self.voice.getting = Some(0.001);
        let p = self.pack();
        self.say(format!("Getting the voice pack ({} MB)…", pack_mb(p)));
        let (dir, say) = (self.pack_dir(), self.sayer());
        std::thread::spawn(move || {
            let r = match dir {
                Some(d) => fetch_pack(&d.join(p.1), p, &|f| say(Msg::Getting(f))),
                None => Err("nowhere to keep it".into()),
            };
            say(Msg::Got(r));
        });
    }

    fn pack_remove(&mut self) {
        self.voice.ready = false;
        self.wake_sync();
        self.voice.wh = None; // (let go: its memory back)
        if let Some(d) = self.pack_dir() {
            pack_drop(d, None); // (Whisper's files stay: they time plain lyrics, and Lyrics timing's row removes them)
        }
        self.say(if cfg!(windows) { "Voice pack removed: voice control uses Windows' own" } else { "Voice pack removed" });
    }

    // Settings › Lyrics timing › Get: Whisper's files into the voice folder itself, each checked as the pack's are
    fn lyr_get(&mut self) {
        if self.voice.lget.is_some() || self.voice.lyr {
            return;
        }
        self.voice.lget = Some(0.001);
        self.say(format!("Getting lyrics timing ({} MB)…", pack_mb(&LYR)));
        let (dir, say) = (self.pack_dir(), self.sayer());
        std::thread::spawn(move || {
            let r = match dir {
                Some(d) => fetch_pack(&d, &LYR, &|f| say(Msg::LyrGetting(f))),
                None => Err("nowhere to keep it".into()),
            };
            say(Msg::LyrGot(r));
        });
    }

    fn lyr_remove(&mut self) {
        (self.voice.lyr, self.voice.wh, self.voice.heyrun) = (false, None, None); // (the recognizer let go, Hey's copy too: Whisper's files with it)
        self.store.set("netherflow.lyrtime", "");
        self.wake_sync();
        if let Some(d) = self.pack_dir() {
            std::thread::spawn(move || {
                for _ in 0..40 {
                    let left = LYR.3.iter().flat_map(|f| [d.join(f.0), d.join(format!("{}.part", f.0))]).filter(|p| p.exists() && std::fs::remove_file(p).is_err()).count();
                    if left == 0 {
                        let _ = std::fs::remove_dir(&d); // (the voice folder, if that's all it held)
                        return;
                    }
                    std::thread::sleep(Duration::from_millis(250));
                }
            });
        }
        self.say("Lyrics timing removed");
    }

    // ---------- "Hey NetherFlow" ----------

    // its Settings row, or the mic's offer (the page's setWake): the first time, what it means, asked
    fn set_wake(&mut self, on: bool, from_mic: bool) {
        if on && self.store.get("netherflow.heyok").is_empty() {
            return self.voice.ask = Some((Dlg::Hey(from_mic), self.t));
        }
        self.wake_on(on, from_mic);
    }

    fn wake_on(&mut self, on: bool, from_mic: bool) {
        (self.voice.hey, self.voice.paused) = (on, false);
        self.store.set("netherflow.wake", if on { "On" } else { "" });
        if on && !self.voice.ready {
            self.pack_get(); // (it starts once the pack's here)
        }
        self.wake_sync();
        if on && from_mic {
            self.say_for("Listening for \"Hey NetherFlow\": say it any time", 5.);
        }
    }

    // listening when it's on, the pack's here and the mic button hasn't paused it — never in an off-screen run without
    // its recording
    fn wake_sync(&mut self) {
        let want = cfg!(windows) && self.voice.hey && self.voice.ready && !self.voice.paused && (!self.o.offscreen || mic().is_some());
        if want && self.voice.heyrun.is_none() {
            let words = CMDS.iter().map(|s| s.to_string()).chain(self.voice_names().into_iter().map(|n| n.0)).collect();
            if let Some(wh) = self.whisper() {
                self.voice.heyrun = Some(hey::start(words, mic().unwrap_or_default(), wh, self.sayer()));
            }
        } else if !want && self.voice.heyrun.is_some() {
            self.wake_disarm(true);
            self.voice.heyrun = None; // (its thread stops, the mic let go)
        }
    }

    fn hey_pause(&mut self, paused: bool) {
        self.voice.paused = paused;
        self.wake_sync();
        self.say(if paused { "Not listening for \"Hey NetherFlow\" till you click the mic" } else { "Listening for \"Hey NetherFlow\"" });
    }

    fn hey_send(&self, m: HeyMsg) {
        if let Some(h) = &self.voice.heyrun {
            let _ = h.send(m);
        }
    }

    // what it heard: after the chime, what you want; else "Hey NetherFlow…", or nothing to do (the page's wakeAct)
    fn wake_act(&mut self, text: String, armed: bool) {
        if armed {
            // (put away meanwhile — Escape, a press on it —: not done after all)
            if !text.is_empty() && (self.voice.armed.is_some() || self.voice.over.is_some()) {
                let was = self.voice.heywas.take();
                self.wake_disarm(false);
                self.voice_said(text, was);
            }
            return;
        }
        let Some(rest) = said::after_wake(&text) else { return };
        if self.voice.busy {
            return;
        }
        self.note("voice chime".into());
        if !self.o.mute {
            hey::chime();
        }
        if !rest.is_empty() {
            return self.voice_said(rest, None);
        }
        // ("Hey NetherFlow" alone: listening for what you want, the music paused meanwhile)
        self.voice.heywas = self.now_playing();
        self.pause_now();
        self.eng.hush();
        self.voice.armed = Some(self.t + 7.);
        self.hey_send(HeyMsg::Arm(true));
        self.voice.lv = 0.;
        self.voice.over = Some(Over::new("Listening…", "Say a song or an artist, or \"next\", \"pause\", \"volume 40\"…", None));
    }

    fn wake_disarm(&mut self, resume: bool) {
        let was = self.voice.heywas.take();
        if self.voice.armed.take().is_some() && resume {
            self.play_again(was);
        }
        self.hey_send(HeyMsg::Arm(false));
    }
}

// why nothing was heard, in words, and what helps
fn unheard(why: &str) -> (&'static str, &'static str) {
    const PHONE: bool = cfg!(target_os = "android");
    const WIN: bool = cfg!(windows);
    match why {
        "voice pack" => ("The voice pack didn't start", "Remove it in Settings › Voice pack, then get it again"),
        "none" => ("This phone has no speech recognition", "Speech Services by Google adds it"),
        "language" if PHONE => ("Your phone's speech recognition doesn't know its language", "Add the language in Android's speech settings"),
        "network" => ("Your phone's speech recognition isn't online", "Check the internet and try again"),
        "busy" => ("Your phone's speech recognition is busy", "Tap the mic and try again"),
        "service" => ("Your phone's speech recognition can't use the microphone", "Allow it for the speech app: Android Settings › Apps"),
        "in use" => ("The microphone is in use", "Try again once the other app is done"),
        "no microphone" if PHONE => ("The microphone isn't allowed", "Allow it: Android Settings › Apps › NetherFlow › Permissions"),
        "denied" => ("The microphone isn't allowed", "Allow apps to use it: Windows Settings › Privacy › Microphone"),
        "language" => ("Windows has no speech recognition for its language", "Get the voice pack in Settings › Voice pack"),
        "no microphone" if WIN => ("No microphone found", "Plug one in, or allow it: Windows Settings › Privacy › Microphone"),
        "no microphone" => ("No microphone found", "Plug one in, or pick it in your sound settings"),
        "silent" if WIN => ("Your microphone gives no sound", "Unmute it, or pick another: Windows Settings › System › Sound"),
        "silent" => ("Your microphone gives no sound", "Unmute it, or pick another in your sound settings"),
        _ => ("Didn't catch that", "Tap the mic and try again"),
    }
}

// an older voice pack here and not the new one: the Whisper pack (its files not got for Lyrics timing), or one of the
// picked Moonshine pack's files there but not the pinned one's size (a pack half got leaves only its .part, and whole files)
fn update_due(d: Option<&Path>, p: &Pack, lyr: bool, lyr_got: bool) -> bool {
    let Some(d) = d else { return false };
    !pack_here(d, p) && (lyr && !lyr_got || p.3.iter().any(|f| std::fs::metadata(d.join(p.1).join(f.0)).is_ok_and(|m| m.len() != f.1)))
}

// the packs' own files (all but `keep`'s), then their folders and the voice folder if that's all they held — tried
// again for a while, should one still be in use
fn pack_drop(d: PathBuf, keep: Option<&'static str>) {
    std::thread::spawn(move || {
        let gone: Vec<&Pack> = PACKS.iter().filter(|p| Some(p.1) != keep).collect();
        for _ in 0..40 {
            let files = gone.iter().flat_map(|p| p.3.iter().map(|f| f.0).chain([ENC]).flat_map(move |f| [Path::new(p.1).join(f), Path::new(p.1).join(format!("{f}.part"))]));
            if files.map(|f| d.join(f)).filter(|p| p.exists() && std::fs::remove_file(p).is_err()).count() == 0 {
                for p in &gone {
                    let _ = std::fs::remove_dir(d.join(p.1));
                }
                let _ = std::fs::remove_dir(&d);
                return;
            }
            std::thread::sleep(Duration::from_millis(250));
        }
    });
}

// a part of a file, or as much of it as came — asked for again, a moment later each time, while the connection fails it
// (one that failed once lost the whole pack: 29 Dec); never while there's no internet, nor by a server that said till when
fn part_of(url: &str, from: u64, last: u64) -> Result<(u16, Option<u64>, Vec<u8>), String> {
    let mut r = Err(String::new());
    for wait in [0, 1, 2, 4, 8, 16] {
        std::thread::sleep(Duration::from_secs(wait));
        if wait > 0 && crate::net::offline() {
            continue;
        }
        r = crate::net::part_in(url, from, last, 20, true);
        if crate::net::told(url) || matches!(&r, Ok((code, _, b)) if *code < 500 && (*code != 206 || !b.is_empty())) {
            break;
        }
    }
    r
}

// the pack's files, each from its address a part at a time — exactly it (its size and SHA-256) or not kept at all; how
// far it's got told as it goes. One that can't be got: by its name.
fn fetch_pack(dir: &Path, p: &Pack, seen: &dyn Fn(f32)) -> Result<(), String> {
    use std::io::Write;
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let total: u64 = p.3.iter().map(|f| f.1).sum();
    let mut had = 0u64;
    for &(name, size, sha) in p.3 {
        let file = dir.join(name);
        if have(dir, name, size) {
            had += size;
            continue;
        }
        let url = format!("{}{}{name}", p.2, if name.ends_with(".onnx") { "onnx/" } else { "" });
        let part = dir.join(format!("{name}.part"));
        let got = (|| -> Result<(), String> {
            let mut out = std::fs::File::create(&part).map_err(|e| e.to_string())?;
            let mut h = ring::digest::Context::new(&ring::digest::SHA256);
            let mut n = 0u64;
            while n < size {
                let (code, all, b) = part_of(&url, n, (n + STEP).min(size) - 1)?;
                if !(code == 206 || code == 200 && n == 0) || b.is_empty() || all.is_some_and(|a| a != size) {
                    return Err(format!("HTTP {code}"));
                }
                out.write_all(&b).map_err(|e| e.to_string())?;
                h.update(&b);
                n += b.len() as u64;
                seen(((had + n) as f64 / total as f64) as f32);
                if code == 200 {
                    break; // (the whole of it at once)
                }
            }
            let hex: String = h.finish().as_ref().iter().map(|b| format!("{b:02x}")).collect();
            if n != size || hex != sha {
                return Err("not the file it should be".into());
            }
            Ok(())
        })();
        if let Err(e) = got.and_then(|_| std::fs::rename(&part, &file).map_err(|e| e.to_string())) {
            let _ = std::fs::remove_file(&part);
            return Err(format!("{name}: {e}"));
        }
        had += size;
    }
    Ok(())
}

// the Voice pack row's one choice while it's on its way: "Getting… N%" (made once, kept for the app's life)
fn getting(n: usize) -> &'static [&'static str] {
    static ALL: OnceLock<Vec<&'static [&'static str]>> = OnceLock::new();
    ALL.get_or_init(|| (0..=100).map(|n| &*Box::leak(Box::new([&*Box::leak(format!("Getting… {n}%").into_boxed_str())])) as &'static [&'static str]).collect())[n.min(100)]
}

// what it shows while it listens, and then what it heard and did (.voice-ui): 460 wide at most, its foot 118 above the
// window's; the ring on the left, the words beside it, its hint under them
fn over_ui(ui: &mut egui::Ui, p: &egui::Painter, th: &Th, w: f32, h: f32, o: &Over) -> bool {
    let bw = 460f32.min(w - 32.);
    let tw = bw - 42. - 38. - 16.;
    let white = Color32::WHITE;
    let tg = txt(&o.text, 20., Fam::SerifI, white).lh(24.).wrap(tw).galley(p);
    let hg = (!o.hint.is_empty()).then(|| lbl(&o.hint, fade(white, 0.7)).lh(16.8).wrap(tw).galley(p));
    // (its grid's two rows, the ring across both: the room it needs beyond them shared between them, as CSS shares it)
    let (mut r1, mut r2) = (tg.size().y.max(24.), hg.as_ref().map_or(0., |g| g.size().y));
    let spare = (38. - (r1 + 4. + r2)).max(0.) * 0.5;
    (r1, r2) = (r1 + spare, r2 + spare);
    let ch = r1 + 4. + r2;
    let r = Rect::from_min_size(pos2((w - bw) * 0.5, h - 118. - ch - 34.), vec2(bw, ch + 34.));
    p.add(RectShape::filled(r, 22., fade(th.a, 0.3)).with_blur_width(44.));
    if !crate::themes::look::slab(p, th, r, 22., 1.) {
        p.rect_filled(r, 22., ui::mix(ui::rgb(0x050505), th.a, 0.14));
        p.rect_stroke(r, 22., Stroke::new(1., fade(th.a, 0.45)), StrokeKind::Inside);
    }
    let pressed = ui.interact(r, egui::Id::unique("voice-ui"), Sense::CLICK).clicked();
    let (x, y) = (r.left() + 21., r.top() + 17.);
    let ring = pos2(x + 19., y + ch * 0.5);
    if o.lv > 0.005 {
        p.circle_filled(ring, 19. + o.lv * 14., fade(th.a, 0.32)); // (it swells with your voice)
    }
    p.circle_filled(ring, 19., th.a);
    crate::themes::look::dome(p, ring, 19., 999.);
    p.galley(pos2(x + 54., y + (r1 - tg.size().y) * 0.5), tg, white);
    if let Some(g) = hg {
        p.galley(pos2(x + 54., y + r1 + 4. + (r2 - g.size().y) * 0.5), g, white);
    }
    pressed
}

// a question's words (.consent p: the system's face, 14 px on lines of 1.7 — Import's dialogs' para), `bold` in them bold
fn para(p: &egui::Painter, words: &str, bold: &str, col: Color32, w: f32) -> Arc<egui::Galley> {
    let marked = if bold.is_empty() { words.to_string() } else { words.replacen(bold, &format!("*{bold}*"), 1) };
    crate::bridge::para(p.ctx(), &marked, 14., 23.8, col, w)
}

// a pill (the page's .pill: the mood's colour, the words in the page's) or a ghost one (.pill.ghost: a ring), its right
// side at `right`; its left side back, and whether it was pressed
#[allow(clippy::too_many_arguments)]
pub(crate) fn pill(ui: &mut egui::Ui, p: &egui::Painter, th: &Th, id: &str, right: f32, cy: f32, words: &str, ghost: bool) -> (f32, bool) {
    let t = lbl(words, if ghost { th.a } else { th.bg }).w(500.);
    let tw = t.width(p);
    let (bw, bh) = if ghost { (tw + 32., 36.8) } else { (tw + 40., 38.8) };
    let r = Rect::from_min_size(pos2(right - bw, cy - bh * 0.5), vec2(bw, bh));
    let hr = ui::hit(ui, id, r, words); // (the page's pills: no hover of their own)
    if ghost {
        ui::Txt { col: crate::themes::look::ghost(p, th, r), ..t }.paint(p, pos2(r.left() + 14., cy), Align2::LEFT_CENTER);
    } else {
        crate::themes::look::pill(p, th, r);
        t.paint(p, r.center(), Align2::CENTER_CENTER);
    }
    (r.left(), hr.clicked())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pack() {
        for (g, p) in GET.iter().zip(&PACKS) {
            assert_eq!(*g, format!("{} | {} MB", p.0, pack_mb(p)), "the row says each pack's size as the page rounds it");
            assert!(p.3.iter().all(|f| f.2.len() == 64 && f.1 > 0));
        }
        assert!(pack_mb(&PACKS[0]) < 40, "Standard stays small");
        assert_eq!(getting(37), ["Getting… 37%"]);
        assert_eq!(LYR_GET[0], format!("Get | {} MB", pack_mb(&LYR)), "Lyrics timing's row says its size as the page rounds it");
        assert!(LYR.3.iter().all(|f| f.2.len() == 64 && f.1 > 0));
    }

    // the packs got from where they really are, as the app gets them (by hand: NETHERFLOW_VOICE_GET=<folder>)
    #[test]
    #[ignore]
    fn the_real_pack() {
        let d = PathBuf::from(std::env::var_os("NETHERFLOW_VOICE_GET").expect("NETHERFLOW_VOICE_GET=<folder>"));
        for p in PACKS.iter().rev() {
            let t0 = std::time::Instant::now();
            let r = fetch_pack(&d.join(p.1), p, &|f| eprintln!("{} {:.0}% at {:.1} s", p.0, 100. * f, t0.elapsed().as_secs_f32()));
            assert_eq!(r, Ok(()), "{}", p.0);
        }
    }

    #[test]
    fn the_update_box() {
        let d = std::env::temp_dir().join(format!("nf-voice-update-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let p = &PACKS[1];
        assert!(!update_due(None, p, true, false), "nowhere to keep a pack: nothing asked");
        assert!(!update_due(Some(&d), p, false, false), "nothing here: nothing to update");
        assert!(update_due(Some(&d), p, true, false), "the older Whisper pack, no Moonshine: asked");
        assert!(!update_due(Some(&d), p, true, true), "Whisper got for Lyrics timing alone: not an older pack");
        std::fs::create_dir_all(d.join(p.1)).unwrap();
        std::fs::write(d.join(p.1).join(format!("{}.part", p.3[0].0)), b"half").unwrap();
        assert!(!update_due(Some(&d), p, false, false), "a pack half got isn't an older one");
        std::fs::write(d.join(p.1).join(p.3[2].0), b"an older tokenizer").unwrap();
        assert!(update_due(Some(&d), p, false, false), "a Moonshine file not the pinned one's size: asked");
        for f in p.3 {
            std::fs::File::create(d.join(p.1).join(f.0)).and_then(|x| x.set_len(f.1)).unwrap();
        }
        assert!(!update_due(Some(&d), p, true, false), "the new pack here: nothing asked");
        let _ = std::fs::remove_dir_all(&d);
    }
}
