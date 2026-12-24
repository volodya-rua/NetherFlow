// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// Sing (the page's "Sing (the mic by the like button)"): karaoke — the voice turned down, the lyrics big. Its bar's slider:
// how much of the voice stays (none to all), kept. The voice taken out by the sound engine: by its AI where AI karaoke's
// pack is here (Spleeter's two nets — got in Settings › AI karaoke, or built in beside the app — and SCNet as well where
// it's beside the app: the engine runs that one where it can, as the page hands them over), each part of the song made in
// the AI's own program (this app started again with --ai: ../sound/src/ai.rs) and played in the song's own place; till a
// part's ready, and without the pack, the engine's standard voice remover (its fx "sing": the voice in the middle taken
// out, 90 Hz to 21 kHz).
use crate::screen::Cx;
use crate::settings::{Kind, Row};
use crate::ui::{self, fade, txt, Fam};
use crate::{icons, net, App};
use eframe::egui::{self, pos2, vec2, Align2, Color32, Pos2, Rect, Sense, Stroke};
use serde_json::{json, Value};
use std::cell::Cell;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

// the pack (the page's AI_FILES, less ONNX Runtime's web files: Windows' own ML runs the nets here), where it's got from,
// each file's size and SHA-256
const RELEASE: &str = "https://github.com/volodya-rua/NetherFlow/releases/download/ai-karaoke-1/";
const PACK: [(&str, u64, &str); 2] = [
    ("spleeter-vocals.int8.onnx", 26238864, "6e9721864c0c1a6d86eaae92de71637b2daeb3df769c9c536053b46be8dd10aa"),
    ("spleeter-accompaniment.int8.onnx", 26238869, "53a96a0d1520b45b8f3cc53262e3725defb686fc3a17490932f050721f4583f1"),
];
// (SCNet: never got, only built in beside the app — handed over where it's exactly this file)
const SCNET: (&str, u64, &str) = ("scnet-vocals.onnx", 41511760, "83a7dcac1ace612b162bc8ac98329ab8628c39ce1e59ce541bb91c410e11b345");
// (the page's AI_PACK_LIVE: no Get offered till the release is up — Legal's point. The tests' stand-in has it up)
const LIVE: bool = false;
const GET: &str = "Get | 52 MB"; // (its size, as the page rounds it: checked below)
const STEP: u64 = 4 << 20; // (asked for 4 MB at a time)

// the AI's parts (the page's AI_SR, AI_SEG, AI_N): 524288 samples at 44.1 kHz each, the first 4096 before its start
const SR: f64 = 44100.;
const SEG: f64 = 524288.;
const N: f64 = 4096.;
fn part_at(t: f64) -> i64 {
    ((t * SR + N) / SEG).floor() as i64
}
fn part_start(p: i64) -> f64 {
    (p as f64 * SEG - N) / SR
}
// (SCNet given up for Spleeter's on a computer too slow for it, or where it stops running: the engine's own doing —
// ../sound/src/ai.rs's SLOW — said as "ai-net")

// the bar's mic (.singbar svg: 18 px, stroked in the accent, 1.8)
static MIC: icons::Icon = icons::Icon { w: 24., h: 24., sw: 1.8, round: false, parts: &[icons::P::SR(9., 3., 6., 11., 3.), icons::P::S("M5.5 11a6.5 6.5 0 0 0 13 0M12 17.5V21")] };

/// The player bar's Sing button while Sing's on, over its filled mic: the page's stroke in the accent (1, its default)
/// round the mic, its stand too (screen.rs).
pub static RING: icons::Icon = icons::Icon { w: 24., h: 24., sw: 1., round: false, parts: &[icons::P::SR(9., 3., 6., 11., 3.), icons::P::S("M5.5 11a6.5 6.5 0 0 0 13 0M12 17.5V21")] };

/// What a press of this part's does: Act::Sing(..) in a screen's `acts`, done in sing_act.
#[derive(Clone, PartialEq, Debug)]
pub enum Act {
    /// The player's Sing button.
    Toggle,
    /// On (said "sing") or off (the bar's Done).
    Set(bool),
    /// The bar's slider: how much of the voice stays, 0 to 100.
    Voice(f64),
    /// The bar's Get AI karaoke.
    Get,
}

/// What its threads say back.
pub enum Msg {
    Getting(f32),
    Got(Result<(), String>),
    /// The nets made ready for the engine (its own copies of them): the line that hands them over.
    Nets(Value),
}

#[derive(Default, Clone, Copy, PartialEq)]
enum Nets {
    #[default]
    No,
    Coming,
    Handed,
}

#[derive(Default)]
pub struct State {
    /// Sing on (never kept: off at each start, as the page has it).
    pub on: bool,
    seen: bool, // (touched in this run: its line in the tests' log)
    local: bool, // (the pack built in beside the app: nothing to get or remove)
    ready: bool,
    getting: Option<f32>,
    broken: bool, // (the AI won't run here: the standard voice remover from now on — the page's ai.broken)
    nets: Nets,
    song: Option<String>, // (the song the AI's making, by its id)
    parts: HashSet<i64>,
    total: i64,
    got: f64,
    ai: bool, // (the engine told to play the AI's version — the page's rust.ai — and with how much of the voice)
    ai_voice: f64,
    net: String,
    at: f64, // (when it was last kept in step: every half second)
    drawn: Cell<(f32, f64)>, // (the lyrics' size the stage last drew at, and when: the tests' log)
    meter: (f64, u32, (bool, bool, u64)), // (the tests': the voice's share of what the engine plays, summed since Sing last changed)
}

impl Drop for State {
    // the engine's copies of the nets (they're let go when it ends, and it may not get to it as the app closes)
    fn drop(&mut self) {
        for f in handed_all() {
            let _ = std::fs::remove_file(f);
        }
    }
}

impl App {
    pub fn sing_start(&mut self) {
        // the pack: built in beside the app (its ai folder), or got before (the profile's)
        self.sing.local = PACK.iter().all(|f| size_is(&beside().join(f.0), f.1));
        let dir = self.sing_dir();
        self.sing.ready = self.sing.local || dir.as_ref().is_some_and(|d| PACK.iter().all(|f| size_is(&d.join(f.0), f.1)));
        if let Some(d) = dir.filter(|_| self.sing.local) {
            for f in PACK {
                let _ = std::fs::remove_file(d.join(f.0)); // (a copy got before it was built in: not kept twice)
            }
        }
    }

    /// Another song: the AI's parts for the one before let go at once (the engine plays them by where the song is,
    /// whichever song it is).
    pub fn sing_song(&mut self, t: &crate::model::Track, _at: f64) {
        if self.sing.song.as_ref().is_some_and(|s| *s != t.id) {
            self.sing_off();
            self.eng.send(json!({ "op": "aiclear" }));
            self.sing.song = None;
            self.sing.parts.clear();
        }
    }

    pub fn sing_act(&mut self, ctx: &egui::Context, a: Act) {
        self.sing.seen = true;
        match a {
            Act::Toggle => self.sing_set_on(ctx, !self.sing.on),
            Act::Set(on) => self.sing_set_on(ctx, on),
            Act::Voice(v) => {
                self.store.set("netherflow.voice", v.clamp(0., 100.).to_string());
                self.eq_route();
                self.sing_sync();
            }
            Act::Get => self.sing_get(),
        }
    }

    // the page's setSing: the stage on the lyrics, the voice remover told, the AI kept in step
    fn sing_set_on(&mut self, ctx: &egui::Context, on: bool) {
        self.sing.on = on;
        if on && self.view() != "Lyrics" {
            self.set(ctx, "Show", "Lyrics".into());
            self.home = false;
        }
        self.eq_route();
        self.sing_sync();
        self.say(if on { "Sing: the voice turned down" } else { "Sing off" });
    }

    pub fn sing_msg(&mut self, m: Msg) {
        match m {
            Msg::Getting(f) if self.sing.getting.is_some() => self.sing.getting = Some(f.max(0.001)),
            Msg::Getting(_) => {}
            Msg::Got(r) => {
                self.sing.getting = None;
                match r {
                    Ok(()) => {
                        self.note("sing pack ready".into());
                        (self.sing.ready, self.sing.broken) = (true, false);
                        self.say("AI karaoke is ready: the singer goes, the music stays");
                    }
                    Err(e) => {
                        self.note(format!("sing pack failed | {e}"));
                        self.toast = Some(("Couldn't get AI karaoke: check the internet and try again".into(), self.t, self.t + 6.));
                    }
                }
                self.sing_sync();
            }
            Msg::Nets(m) => {
                if self.sing.nets != Nets::Coming {
                    return;
                }
                if m["scnet"] == "" && (m["vocals"] == "" || m["acc"] == "") {
                    return self.sing_broke("the nets not handed over");
                }
                self.note(format!("sing ai nets | scnet {} | spleeter {}", m["scnet"] != "", m["vocals"] != ""));
                self.eng.send(m);
                self.sing.nets = Nets::Handed;
                match self.sing.song.clone() {
                    Some(s) => self.eng.send(json!({ "op": "ai-song", "id": 0, "song": s, "from": self.sing_from() })),
                    None => self.eng.send(json!({ "op": "ai-stop" })), // (Sing off meanwhile: its program not left running)
                }
            }
        }
    }

    /// What the engine's AI says (engine.rs: its "ai-…" lines).
    pub fn sing_ev(&mut self, v: Value) {
        let ev = v["ev"].as_str().unwrap_or("");
        let this = v["song"].as_str().is_some_and(|s| self.sing.song.as_deref() == Some(s));
        match ev {
            "ai-net" => {
                self.sing.net = v["net"].as_str().unwrap_or("").to_string();
                self.note(format!("sing ai-net {} | {}", self.sing.net, v["msg"].as_str().unwrap_or("-")));
            }
            "ai-total" | "ai-got" if this => {
                if let Some(n) = v["total"].as_i64() {
                    self.sing.total = n;
                }
                if let Some(f) = v["f"].as_f64() {
                    self.sing.got = f;
                }
            }
            "ai-gpu" => self.note(format!("sing ai-gpu {}", v)),
            "ai-part" if this => {
                self.sing.parts.insert(v["p"].as_i64().unwrap_or(-1));
                self.sing_sync();
            }
            // (a part of a song since left — another picked: the engine's AI drops one made after that; the tests look)
            "ai-part" => self.note(format!("sing ai-part of a song left | {}", v["p"])),
            "ai-error" if this || v["song"].is_null() => self.sing_broke(v["msg"].as_str().unwrap_or("")),
            _ => {}
        }
    }

    // the page's aiBroke
    fn sing_broke(&mut self, why: &str) {
        self.note(format!("sing ai broke | {why}"));
        if self.sing.broken {
            return;
        }
        self.sing.broken = true;
        self.sing_off();
        self.eng.send(json!({ "op": "ai-stop" }));
        self.sing.nets = Nets::No;
        self.eq_route();
        self.toast = Some(("No AI karaoke here: Sing uses the standard voice remover".into(), self.t, self.t + 6.));
    }

    pub fn sing_tick(&mut self, ctx: &egui::Context) {
        if self.sing.on && self.t - self.sing.at >= 0.5 {
            self.sing_sync();
        }
        if self.sing.on {
            ctx.request_repaint_after(std::time::Duration::from_millis(500));
        }
        if self.sing.seen {
            let key = (self.sing.on, self.sing.ai, self.sing_voice().to_bits());
            let now = if self.playing { self.eng.live().map(share) } else { None };
            let m = &mut self.sing.meter;
            if m.2 != key {
                *m = (0., 0, key);
            }
            if let Some(x) = now {
                (m.0, m.1) = (m.0 + x, m.1 + 1);
            }
        }
    }

    // ---------- the AI, kept in step with the song (the page's rustAiSync) ----------

    fn sing_wanted(&self) -> bool {
        let s = &self.sing;
        s.on && s.ready
            && !s.broken
            && self.pl.current.as_ref().is_some_and(|c| c.ep.is_empty()) // (a song: not a podcast's episode)
            && self.resume.is_none()
            && !self.status.starts_with('●')
            && !self.stuck() // (its sound in the engine's player: not still being found, nor none)
            && self.fs.as_ref().map_or(true, |r| r.preview.is_none()) // (not the catalogue's 30-second preview)
            && !self.casting()
    }

    fn sing_sync(&mut self) {
        self.sing.at = self.t;
        let Some(cur) = self.pl.current.as_ref().map(|c| c.id.clone()).filter(|_| self.sing_wanted()) else {
            self.sing_off();
            if !self.sing.on && self.sing.song.take().is_some() {
                self.eng.send(json!({ "op": "ai-stop" })); // (its program ended: everything it held let go)
                self.eng.send(json!({ "op": "aiclear" }));
                self.sing.parts.clear();
            }
            return;
        };
        if self.sing.song.as_ref() != Some(&cur) {
            self.sing_off();
            if self.playing {
                (self.sing.song, self.sing.total, self.sing.got) = (Some(cur.clone()), 0, 0.);
                self.sing.parts.clear();
                if self.sing.nets == Nets::Handed {
                    self.eng.send(json!({ "op": "ai-song", "id": 0, "song": cur, "from": part_at(self.clock().0).max(0) }));
                }
            }
            return;
        }
        match self.sing.nets {
            Nets::No => return self.sing_hand(),
            Nets::Coming => return,
            Nets::Handed => {}
        }
        // (the part playing not ready: the voice remover till it is, and that part next; the next one asked for 6 s ahead)
        let t = self.clock().0 + 0.06;
        let p = part_at(t);
        let have = self.sing.parts.contains(&p);
        if !have {
            self.eng.send(json!({ "op": "ai-song", "id": 0, "song": cur, "from": p.max(0) }));
        } else if part_start(p + 1) - t < 6. && !self.sing.parts.contains(&(p + 1)) && p + 1 < self.sing.total {
            self.eng.send(json!({ "op": "ai-song", "id": 0, "song": cur, "from": p + 1 }));
        }
        let v = self.sing_voice() / 100.;
        if have != self.sing.ai || v != self.sing.ai_voice {
            (self.sing.ai, self.sing.ai_voice) = (have, v);
            self.eng.send(json!({ "op": "ai", "id": 0, "on": have, "voice": v }));
            self.eq_route();
        }
    }

    // the engine's AI's version not played (the song's own sound, and the voice remover)
    fn sing_off(&mut self) {
        if self.sing.ai {
            self.sing.ai = false;
            self.eng.send(json!({ "op": "ai", "id": 0, "on": false }));
            self.eq_route();
        }
    }

    // the first part not ready, from where the song is
    fn sing_from(&self) -> i64 {
        let p = part_at(self.clock().0 + 0.06).max(0);
        (p..p + 1000).find(|q| !self.sing.parts.contains(q)).unwrap_or(p)
    }

    // the nets to the engine: its own copies (it deletes what it's handed once it's done with them) — Spleeter's two, and
    // SCNet where it's beside the app (exactly that file, as the page checks it; the engine leaves it where it's too slow)
    fn sing_hand(&mut self) {
        self.sing.nets = Nets::Coming;
        let dir = if self.sing.local { Some(beside()) } else { self.sing_dir() };
        let scnet = beside().join(SCNET.0);
        let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
        std::thread::spawn(move || {
            let ok = size_is(&scnet, SCNET.1) && std::fs::read(&scnet).is_ok_and(|b| hex(ring::digest::digest(&ring::digest::SHA256, &b).as_ref()) == SCNET.2);
            let sc = if ok { give(&scnet, SCNET.0) } else { String::new() };
            let [v, a] = PACK.map(|f| dir.as_ref().map_or(String::new(), |d| give(&d.join(f.0), f.0)));
            let _ = tx.send(crate::Msg::Sing(Msg::Nets(json!({ "op": "ai-model", "scnet": sc, "vocals": v, "acc": a }))));
            ctx.request_repaint();
        });
    }

    /// Spleeter's two nets (the voice's, the music's) where the AI karaoke pack is on this computer — built in beside the
    /// app, or got — for the lyrics' timing (lyrics/words.rs: the voice alone, once a song).
    pub fn sing_nets(&self) -> Option<(String, String)> {
        [Some(beside()), self.sing_dir()].into_iter().flatten().find(|d| PACK.iter().all(|f| size_is(&d.join(f.0), f.1))).map(|d| (d.join(PACK[0].0).to_string_lossy().into_owned(), d.join(PACK[1].0).to_string_lossy().into_owned()))
    }

    /// Sing's voice remover, for the engine's fx (eq.rs): how much of the voice it takes out — none while the AI's version
    /// plays (the page's `ai.on ? 0 : singAmount()`).
    pub fn sing_fx(&self) -> Value {
        let a = if self.sing.on && !self.sing.ai { 1. - self.sing_voice() / 100. } else { 0. };
        if a == 0. {
            json!(0)
        } else {
            json!(a)
        }
    }

    /// The lyrics' size (lyrics.rs): big while singing (the page's --ls, 1.3 at least).
    pub fn sing_ls(&self, ls: f32) -> f32 {
        let v = if self.sing.on { ls.max(1.3) } else { ls };
        self.sing.drawn.set((v, self.t));
        v
    }

    fn sing_voice(&self) -> f64 {
        voice_of(self.store.get("netherflow.voice"))
    }

    // ---------- the pack: Settings › AI karaoke ----------

    fn sing_dir(&self) -> Option<PathBuf> {
        self.store.dir().map(|d| d.join("ai"))
    }

    fn sing_get(&mut self) {
        if self.sing.getting.is_some() || self.sing.ready {
            return;
        }
        self.sing.getting = Some(0.001);
        let (dir, tx, ctx) = (self.sing_dir(), self.tx.clone(), self.ctx.clone());
        std::thread::spawn(move || {
            let say = |m| {
                let _ = tx.send(crate::Msg::Sing(m));
                ctx.request_repaint();
            };
            let r = match dir {
                Some(d) => fetch(&d, &|f| say(Msg::Getting(f))),
                None => Err("nowhere to keep it".into()),
            };
            say(Msg::Got(r));
        });
    }

    fn sing_remove(&mut self) {
        self.sing_off();
        self.eng.send(json!({ "op": "ai-stop" }));
        (self.sing.ready, self.sing.nets, self.sing.song) = (false, Nets::No, None);
        self.sing.parts.clear();
        // (its files, and the engine's copies of them — the same bytes — tried again for a while should one still be in use)
        let dir = self.sing_dir();
        let mut left: Vec<PathBuf> = handed_all();
        if let Some(d) = &dir {
            left.extend(PACK.iter().flat_map(|f| [d.join(f.0), d.join(format!("{}.part", f.0))]));
        }
        std::thread::spawn(move || {
            for _ in 0..40 {
                left.retain(|p| p.exists() && std::fs::remove_file(p).is_err());
                if left.is_empty() {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(250));
            }
            if let Some(d) = dir {
                let _ = std::fs::remove_dir(d); // (its folder, if that's all it held)
            }
        });
        self.say("AI karaoke removed: Sing uses the standard voice remover");
    }

    pub fn sing_row(&self, label: &str) -> Option<String> {
        (label == "AI karaoke").then(String::new) // (what it offers is what it does: none of it "chosen")
    }

    pub fn sing_set(&mut self, _ctx: &egui::Context, label: &str, v: &str) -> bool {
        if label != "AI karaoke" {
            return false;
        }
        self.sing.seen = true;
        if self.sing.getting.is_none() {
            if v == "Remove" {
                self.sing_remove();
            } else if !self.sing.ready {
                self.sing_get();
            }
        }
        true
    }

    /// Settings' AI karaoke row (settings.rs): Get, how far it's got, Remove — or none, built in or not offered yet.
    pub fn sing_rows(&self, rows: &mut Vec<Row>) {
        let Some(i) = rows.iter().position(|r| r.label == "AI karaoke") else { return };
        match self.sing_choice() {
            Some(c) => rows[i].kind = Kind::Seg(c),
            None => drop(rows.remove(i)),
        }
    }

    fn sing_choice(&self) -> Option<&'static [&'static str]> {
        if self.sing.local || !(offered() || self.sing.ready) {
            return None;
        }
        Some(match self.sing.getting {
            Some(f) => getting((100. * f).round() as usize),
            None if self.sing.ready => &["Remove"],
            None => &[GET],
        })
    }

    // ---------- its bar (.singbar) ----------

    /// Sing's bar over the timeline while it's on (screen.rs, with the player's bar: it goes with Hide controls): the mic,
    /// "Voice" and its slider, how much stays, how far the AI's got, Get AI karaoke, Done.
    pub fn sing_bar(&mut self, ui: &mut egui::Ui, c: &Cx, acts: &mut Vec<crate::Act>) {
        if !self.sing.on || self.home || self.pl.current.is_none() {
            return;
        }
        let (p, th) = (&c.p, c.th);
        let v = self.sing_voice();
        // (the bar's words 11 px, spaced 1.32 — the .lbl's .12 em at the bar's size, kept by its smaller AI words; each
        // as wide as the page's browser makes it, the spacing after its last letter too)
        let voice = word("Voice", th.ink);
        let bare = crate::ui::phone(c.w, c.h) && c.w < 460.5; // (a phone: its "Voice" off, as the page's under 460)
        let vw = if bare { -12. } else { voice.css_width(p) };
        let sw = 220f32.min(0.4 * c.w);
        let pct = if v > 0. { format!("{v}%") } else { "off".into() };
        let pct = word(&pct, th.ink).w(600.);
        let bw = pct.css_width(p).max(11. * 3.2);
        let ai = ai_words(&self.sing);
        let ai = (!ai.is_empty()).then(|| txt(&ai, 11. / 1.2, Fam::Mono, th.a).ls(1.32 / (11. / 1.2)).up());
        let aw = ai.as_ref().map(|t| t.css_width(p));
        let get = self.sing_get_words();
        let gw = get.as_ref().map(|g| word(g, th.a).css_width(p));
        let done_w = word("Done", th.ink).css_width(p);
        // (its 1 px border, 10 and 16 in from it; the slider's own 2 round it, so 30 tall in all: 52)
        let w = 1. + 16. + 18. + 12. + vw + 12. + 2. + sw + 2. + 12. + bw + aw.map_or(0., |a| 12. + a) + gw.map_or(0., |g| 12. + g) + 12. + done_w + 16. + 1.;
        // (at the lyrics' foot, where a layout of its own has them: place.rs)
        // (a phone: inside the screen, 8 from each edge, the slider shrinking for it — 60 at least, as the page's)
        let (sw, w) = if crate::ui::phone(c.w, c.h) && w > c.w - 16. { let s = (sw - (w - (c.w - 16.))).max(60.); (s, w - sw + s) } else { (sw, w) };
        let at = self.place_lyrics().map_or(pos2((c.w - w) * 0.5, c.h - 150. - 52. - if crate::ui::upright(c.w, c.h) { 110. } else if crate::ui::low(c.h) { -56. } else { 0. }), |r| pos2((r.center().x - w * 0.5).min(c.w - w - 8.).max(8.), (r.bottom() + 16.).min(c.h - 8.) - 52.));
        let bar = Rect::from_min_size(at, vec2(w, 52.));
        // (frosted, as the queue's panel is — the page's blur behind it, its hairline and only the page's shadow; on
        // software graphics, plain)
        crate::pages::shadow(p, bar, 26., 10., 40., 0.45);
        if self.still {
            p.rect_filled(bar, 26., fade(th.bg, 0.92));
            p.rect_stroke(bar, 26., Stroke::new(1., th.hair()), egui::StrokeKind::Inside);
        } else {
            let (k, bg) = (ui.ctx().pixels_per_point(), self.pal[0]);
            let pane = crate::gfx::Pane { rect: [bar.min.x * k, bar.min.y * k, bar.width() * k, bar.height() * k], prm: [26. * k, 1., 1., crate::island::hide_pane(self.hide_k())], tint: [bg[0], bg[1], bg[2], 0.78] };
            p.add(crate::gfx::Layer::new(None, vec![pane]).callback(ui.max_rect()));
        }
        ui.interact(bar, egui::Id::unique("sing-bar"), Sense::CLICK); // (nothing under it takes its presses)
        let cy = bar.center().y;
        let mut x = bar.left() + 17.;
        self.icons.paint(p, &MIC, pos2(x + 9., cy), 18., th.a);
        if !bare {
            voice.paint(p, pos2(x + 18. + 12., cy), Align2::LEFT_CENTER);
        }
        x += 18. + 12. + vw + 12.;
        // the slider (.sl, 2 of margin round it): a 2 px line, the accent to where it is; a 16 px knob with its glow; 0 to
        // 100 by 5
        let sl = Rect::from_min_size(pos2(x + 2., cy - 13.), vec2(sw, 26.));
        slider(ui, sl, 16., v, acts);
        let f = (v / 100.) as f32;
        let mid = sl.left() + sw * f;
        p.rect_filled(Rect::from_min_max(pos2(sl.left(), cy - 1.), pos2(mid, cy + 1.)), 1., th.a);
        p.rect_filled(Rect::from_min_max(pos2(mid, cy - 1.), pos2(sl.right(), cy + 1.)), 1., th.ink(0.2));
        let knob = pos2(sl.left() + 8. + (sw - 16.) * f, cy);
        p.add(egui::epaint::RectShape::filled(Rect::from_center_size(knob, vec2(16., 16.)), 8., fade(th.a, 0.6)).with_blur_width(12.));
        p.circle_filled(knob, 8., th.a);
        x += 2. + sw + 2. + 12.;
        pct.paint(p, pos2(x + bw - 1.32, cy), Align2::RIGHT_CENTER); // (on the right of its 3.2 em, its spacing after it)
        x += bw + 12.;
        if let (Some(t), Some(a)) = (ai, aw) {
            t.paint(p, pos2(x, cy), Align2::LEFT_CENTER);
            x += a + 12.;
        }
        if let (Some(g), Some(w)) = (get, gw) {
            if link(ui, p, "sing-get", pos2(x, cy), &g, th.a).clicked() {
                acts.push(crate::Act::Sing(Act::Get));
            }
            x += w + 12.;
        }
        if link(ui, p, "sing-done", pos2(x, cy), "Done", th.ink).clicked() {
            acts.push(crate::Act::Sing(Act::Set(false)));
        }
    }

    /// Its bar's words for the phone's sheet: how much of the voice stays, how far the AI's got, Get AI karaoke's words.
    pub(crate) fn sing_view(&self) -> (f64, String, Option<String>) {
        (self.sing_voice(), ai_words(&self.sing), self.sing_get_words())
    }

    // the bar's Get AI karaoke: shown while it's offered and not here yet
    fn sing_get_words(&self) -> Option<String> {
        (!self.sing.ready && offered()).then(|| match self.sing.getting {
            Some(f) => format!("Getting AI karaoke… {}%", (100. * f).round()),
            None => GET.replacen("Get", "Get AI karaoke", 1),
        })
    }

    // ---------- the tests ----------

    /// The tests' --do names of this part's (`name:arg`): the press each stands for. None: not one of them.
    pub fn sing_named(&self, name: &str, arg: &str) -> Option<Act> {
        match name {
            "sing" => Some(Act::Toggle),
            "singvoice" => arg.parse().ok().map(Act::Voice),
            "singdone" => Some(Act::Set(false)),
            "singget" => Some(Act::Get),
            _ => None,
        }
    }

    /// Its line in the tests' log, written after each --do step, once Sing's been touched.
    pub fn sing_log(&self) -> Vec<String> {
        let s = &self.sing;
        if !s.seen {
            return Vec::new();
        }
        let pack = match s.getting {
            Some(f) => format!("getting {:.0}%", 100. * f),
            None if s.local => "built in".into(),
            None => if s.ready { "ready" } else { "-" }.into(),
        };
        let (ls, at) = s.drawn.get();
        let ls = if self.t - at < 0.5 { ls.to_string() } else { "-".into() };
        let share = if s.meter.1 > 0 { format!("{:.1} dB", s.meter.0 / s.meter.1 as f64) } else { "-".into() };
        let words = ai_words(s);
        vec![format!(
            "   sing on {} | voice {} | fx {} | lyrics {ls} | pack {pack} | ai {} | parts {}/{} | playing ai {} | net {} | words {:?} | get {:?} | row {:?} | share {share}",
            s.on,
            self.sing_voice(),
            self.sing_fx(),
            if s.broken { "broken" } else if s.song.is_some() { "making" } else { "-" },
            s.parts.len(),
            s.total,
            s.ai,
            if s.net.is_empty() { "-" } else { s.net.as_str() },
            words,
            self.sing_get_words().unwrap_or_default(),
            self.sing_choice().map_or("-", |c| c[0])
        )]
    }
}

// how much of the voice stays, as kept (the page's singVoice: 20 when none is)
fn voice_of(s: &str) -> f64 {
    if s.is_empty() {
        return 20.;
    }
    s.parse::<f64>().map_or(20., |v| v.clamp(0., 100.))
}

// how far the AI's got, by the slider (the page's aiShow: singAi)
fn ai_words(s: &State) -> String {
    if !s.on || s.broken || s.song.is_none() {
        return String::new();
    }
    let n = s.parts.len() as i64;
    if s.total == 0 {
        format!("AI: getting the song{}", if s.got > 0. { format!(" {}%", (100. * s.got).round()) } else { "…".into() })
    } else if n < s.total {
        format!("AI: {}%", (100. * n as f64 / s.total as f64).round())
    } else {
        "AI".into()
    }
}

// the voice's band against the bass's in the engine's spectrum (the page's analyser: 512 bins of ~47 Hz at 48 kHz, its
// bytes 80 dB from the floor to the top), in dB
fn share(s: &[u8; 512]) -> f64 {
    let band = |a: usize, b: usize| s[a..=b].iter().map(|&x| x as f64).sum::<f64>() / (b - a + 1) as f64;
    (band(6, 64) - band(1, 1)) * 80. / 255.
}

// the Get button while it's offered: the release up (the tests' stand-in has it up)
fn offered() -> bool {
    LIVE || net::at(RELEASE).is_ok_and(|u| u != RELEASE)
}

// the bar's words (.singbar: 11 px, in capitals)
fn word(s: &str, col: Color32) -> crate::ui::Txt<'_> {
    txt(s, 11., Fam::Mono, col).ls(0.12).up()
}

// the bar's slider (.sl) over `sl`, its knob `knob` across: pressed or dragged, how much of the voice stays — 0 to 100 by 5
fn slider(ui: &mut egui::Ui, sl: Rect, knob: f32, v: f64, acts: &mut Vec<crate::Act>) -> egui::Response {
    let r = ui.interact(sl, egui::Id::unique("sing-voice"), Sense::click_and_drag());
    crate::cursor::hand(&r);
    if let (true, Some(at)) = (r.clicked() || r.dragged(), r.interact_pointer_pos()) {
        let to = (((at.x - sl.left() - knob / 2.) / (sl.width() - knob)).clamp(0., 1.) * 20.).round() as f64 * 5.;
        if to != v {
            acts.push(crate::Act::Sing(Act::Voice(to)));
        }
    }
    // (with the keys, as the page's range of 0 to 100 by 5: an arrow a step, Page Up and Down a tenth, Home and End its ends)
    let by_keys = ui::slider_keys(ui, &r, 5., 10.) as f64;
    if by_keys != 0. && (v + by_keys).clamp(0., 100.) != v {
        acts.push(crate::Act::Sing(Act::Voice((v + by_keys).clamp(0., 100.))));
    }
    ui::keyring(ui, &r, "How much of the voice stays");
    r
}

// the page's .link at the bar's 11 px: capitals, a short line under it that runs its whole width under the pointer (6 over
// and under its line of 17.6; the line 1 above its foot, .5 s eased)
fn link(ui: &mut egui::Ui, p: &egui::Painter, id: &str, at: Pos2, words: &str, col: Color32) -> egui::Response {
    let t = word(words, col);
    let tw = t.css_width(p);
    let r = ui::hit(ui, id, Rect::from_min_size(pos2(at.x, at.y - 14.8), vec2(tw, 29.6)), words);
    let grow = ui.ctx().animate_bool_with_time_and_easing(egui::Id::unique((id, "u")), r.hovered() || r.has_focus(), crate::cursor::secs(0.5), crate::pages::link_ease);
    t.paint(p, at, Align2::LEFT_CENTER);
    p.hline(at.x..=at.x + tw * (0.3 + 0.7 * grow), at.y + 13.3, Stroke::new(1., col));
    r
}

fn beside() -> PathBuf {
    std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.join("ai"))).unwrap_or_default()
}

fn size_is(f: &Path, n: u64) -> bool {
    std::fs::metadata(f).is_ok_and(|m| m.len() == n)
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

// the engine's copy of a net: a hard link (no bytes copied), else a copy; each its own name (the engine deletes the
// last ones it was handed when new ones come)
fn give(src: &Path, name: &str) -> String {
    static K: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let to = std::env::temp_dir().join(format!("netherflow-sing-{}-{}-{name}", std::process::id(), K.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
    if std::fs::hard_link(src, &to).is_ok() || std::fs::copy(src, &to).is_ok() {
        to.to_string_lossy().into_owned()
    } else {
        String::new()
    }
}

// every copy handed to the engine by this run of the app
fn handed_all() -> Vec<PathBuf> {
    let me = format!("netherflow-sing-{}-", std::process::id());
    std::fs::read_dir(std::env::temp_dir()).map_or(Vec::new(), |d| d.flatten().map(|e| e.path()).filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with(&me))).collect())
}

// the pack's files, each from the release a part at a time — exactly it (its size and SHA-256) or not kept at all; how
// far it's got told as it goes. One that can't be got: by its name.
fn fetch(dir: &Path, seen: &dyn Fn(f32)) -> Result<(), String> {
    use std::io::Write;
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let total: u64 = PACK.iter().map(|f| f.1).sum();
    let mut had = 0u64;
    for (name, size, sha) in PACK {
        let file = dir.join(name);
        if size_is(&file, size) {
            had += size;
            continue;
        }
        let part = dir.join(format!("{name}.part"));
        let got = (|| -> Result<(), String> {
            let mut out = std::fs::File::create(&part).map_err(|e| e.to_string())?;
            let mut h = ring::digest::Context::new(&ring::digest::SHA256);
            let mut n = 0u64;
            while n < size {
                let (code, all, b) = net::part(&format!("{RELEASE}{name}"), n, (n + STEP).min(size) - 1)?;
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
            if n != size || hex(h.finish().as_ref()) != sha {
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

// the AI karaoke row's one choice while it's on its way: "Getting… N%" (made once, kept for the app's life)
fn getting(n: usize) -> &'static [&'static str] {
    static ALL: OnceLock<Vec<&'static [&'static str]>> = OnceLock::new();
    ALL.get_or_init(|| (0..=100).map(|n| &*Box::leak(Box::new([&*Box::leak(format!("Getting… {n}%").into_boxed_str())])) as &'static [&'static str]).collect())[n.min(100)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_parts_grid_is_the_pages() {
        assert_eq!(part_at(0.), 0);
        assert_eq!(part_at(part_start(3) + 1e-6), 3);
        assert_eq!(part_at(part_start(3) - 1e-6), 2);
        assert!((part_start(1) - 11.796).abs() < 0.001); // (a part plays for 11.9 s, the first 4096 samples before its start)
    }

    #[test]
    fn the_pack_and_its_get_button() {
        let total: u64 = PACK.iter().map(|f| f.1).sum();
        assert_eq!(GET, format!("Get | {} MB", (total as f64 / 1e6).round()));
        assert!(PACK.iter().chain([&SCNET]).all(|f| f.2.len() == 64 && f.2.bytes().all(|b| b.is_ascii_hexdigit())));
        assert_eq!(getting(37), &["Getting… 37%"]);
    }

    #[test]
    fn how_much_of_the_voice_stays() {
        assert_eq!(voice_of(""), 20.);
        assert_eq!(voice_of("0"), 0.);
        assert_eq!(voice_of("35"), 35.);
        assert_eq!(voice_of("250"), 100.);
        assert_eq!(voice_of("loud"), 20.);
        assert_eq!(format!("{}%", voice_of("35")), "35%");
    }

    #[test]
    fn the_ais_words_by_the_slider() {
        let mut s = State::default();
        s.on = true;
        assert_eq!(ai_words(&s), "");
        s.song = Some("demo:0".into());
        assert_eq!(ai_words(&s), "AI: getting the song…");
        s.got = 0.4;
        assert_eq!(ai_words(&s), "AI: getting the song 40%");
        (s.total, s.parts) = (3, [0].into());
        assert_eq!(ai_words(&s), "AI: 33%");
        s.parts.extend([1, 2]);
        assert_eq!(ai_words(&s), "AI");
        s.broken = true;
        assert_eq!(ai_words(&s), "");
    }

    #[test]
    fn the_voices_share_in_the_spectrum() {
        let mut s = [0u8; 512];
        s[1] = 200;
        for b in &mut s[6..=64] {
            *b = 200;
        }
        assert!(share(&s).abs() < 1e-9);
        for b in &mut s[6..=64] {
            *b = 104;
        }
        assert!((share(&s) + 30.12).abs() < 0.01); // (96 steps of 80/255 dB under the bass)
    }
}
