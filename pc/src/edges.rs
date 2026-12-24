// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
//! The beat on the screen's edges (Settings › Beat on the screen edges: the page's drawEdges): the music, heard as the
//! beat ring hears it, running along all four sides of the window in the look picked — Wave, Bars, Neon, Glow, Aurora,
//! Spikes, Rim, Trace (edges/looks.rs) — over the backdrop and under everything else, with the
//! lyrics as with the cover, while a song is on the player's screen. And the Pictures background: your own pictures
//! behind everything (edges/pictures.rs).

mod looks;
pub(crate) mod pictures;
pub(crate) use pictures::{decode as read_picture, file_box, frames as moving_frames, PICTURES, VIDEOS}; // (Import's Scan a QR code and Everything from Spotify: bridge/)

use crate::model::Track;
use crate::screen::Cx;
use crate::settings::{Kind, Row};
use crate::ui::{self, Th};
use crate::App;
use eframe::egui;
use looks::LOOKS;

/// The rows that show only after a choice (under "Beat on the screen edges"), by their names: the tests' set:Name=Choice.
pub const LABELS: &[&str] = &["Edge look", "Edge size", "Rim motion", "Rim glow", "Rim colours", "Your rim colours", "Rim mix", "Your pictures", "Picture dim", "Picture blur", "Picture change"];
/// The page's EDGE_SIZES: how far in from the sides the edges reach.
const SIZES: &[&str] = &["Small", "Medium", "Large", "Huge"];
const SIZE_K: [f32; 4] = [0.6, 1., 1.5, 2.2];
const GLOWS: &[&str] = &["Soft", "Medium", "Bright"];
/// The page's RIM_MIXES: how much of the rim is the primary colour.
const MIXES: &[&str] = &["50/50", "70/30", "85/15"];
const MIX_K: [f32; 3] = [0.5, 0.7, 0.85];

/// What a press of this part's does: Act::Edges(..) in a screen's `acts`, done in edges_act.
#[derive(Clone, PartialEq, Debug)]
pub enum Act {
    Add(Vec<std::path::PathBuf>), // (pictures to keep for the Pictures background: the tests' --do pictures:a.png|b.png)
    Undo, // (Clear's toast's button: the pictures just cleared, back — the tests' picundo)
}

/// What its threads say back.
pub enum Msg {
    Colour(bool, u32), // (Rim's own colour, picked in the app's picker: the primary or the secondary, 0xRRGGBB)
    Yours(usize, u32), // (one of the Custom mood's colours, picked in the same box: moods.rs)
    Picked(Vec<std::path::PathBuf>), // (your pictures, chosen in Windows' file box: none when it was closed)
    Added(Vec<std::path::PathBuf>, usize, bool), // (kept: their copies, how many couldn't be opened, whether keeping failed)
    Made(u64, Option<(std::sync::Arc<crate::gfx::Pic>, bool, Option<pictures::Moving>)>), // (a copy of the two on screen, for the scene, and a moving one's frames: pictures.rs)
}

#[derive(Default)]
pub struct State {
    ring: Option<crate::cover::Ring>, // (what the edges have heard: a hearing of their own, the beat ring's)
    beat: f64,                        // (when the last beat was, as last seen: a new one is this frame's)
    fx: looks::Fx,
    show: f32,                          // (under a page over the player, faded out — the page's 0.4 s)
    at: Option<egui::layers::ShapeIdx>, // (their place in this frame's drawing: over the backdrop)
    drawn: bool,
    pics: pictures::Pics, // (the Pictures background)
}

/// A colour kept as the page keeps it ("#rrggbb"), if it is one.
fn hex(s: &str) -> Option<u32> {
    (s.len() == 7 && s.starts_with('#') && s[1..].chars().all(|c| c.is_ascii_hexdigit())).then(|| u32::from_str_radix(&s[1..], 16).ok()).flatten()
}

impl App {
    pub fn edges_start(&mut self) {
        self.pictures_start();
    }

    pub fn edges_act(&mut self, _ctx: &egui::Context, a: Act) {
        match a {
            Act::Add(files) => self.pictures_add(files),
            Act::Undo => self.pictures_undo(),
        }
    }

    pub fn edges_msg(&mut self, m: Msg) {
        match m {
            Msg::Colour(primary, c) => self.store.set(if primary { "netherflow.rima" } else { "netherflow.rimb" }, format!("#{c:06x}")),
            Msg::Yours(k, c) => self.custom_set(&format!("{}=#{c:06x}", crate::moods::YOURS[k])),
            Msg::Picked(files) => self.pictures_add(files),
            Msg::Added(kept, bad, failed) => self.pictures_added(kept, bad, failed),
            Msg::Made(tok, made) => self.pictures_made(tok, made),
        }
    }

    pub fn edges_song(&mut self, _t: &Track, _at: f64) {
        self.pictures_song();
    }

    pub fn edges_row(&self, label: &str) -> Option<String> {
        (label == "Beat on the screen edges").then(|| if self.edges_on() { "On" } else { "Off" }.to_string())
    }

    pub fn edges_set(&mut self, _ctx: &egui::Context, label: &str, v: &str) -> bool {
        if self.pictures_set(label, v) {
            return true;
        }
        // (each kept as the page keeps it: its default as nothing)
        let (key, def) = match label {
            "Beat on the screen edges" if v == "On" || v == "Off" => ("netherflow.edges", "Off"),
            "Edge look" if LOOKS.contains(&v) => ("netherflow.edgestyle", "Wave"),
            "Edge size" if SIZES.contains(&v) => ("netherflow.edgesize", "Medium"),
            "Rim motion" if v == "Music" || v == "Still" => ("netherflow.rimmotion", "Music"),
            "Rim glow" if GLOWS.contains(&v) => ("netherflow.rimglow", "Medium"),
            "Rim colours" if v == "Mood" || v == "Custom" => ("netherflow.rimcolours", "Mood"),
            "Rim mix" if MIXES.contains(&v) => ("netherflow.rimmix", "50/50"),
            "Your rim colours" if v == "Primary" || v == "Secondary" => {
                self.rim_pick(v == "Primary");
                return true;
            }
            _ => return false,
        };
        if v == "Custom" && hex(self.store.get("netherflow.rima")).is_none() {
            // (your own start from the colours on screen)
            let m = self.mood_now();
            self.store.set("netherflow.rima", format!("#{:06x}", m.a));
            self.store.set("netherflow.rimb", format!("#{:06x}", m.b));
        }
        self.store.set(key, if v == def { "" } else { v });
        true
    }

    /// The tests' --do: "pictures:a.png|b.png" — pictures given to keep, as if chosen in Windows' box (never opened in a
    /// test); "picundo" — Undo pressed on Clear's toast.
    pub fn edges_named(&self, name: &str, arg: &str) -> Option<Act> {
        if name == "picundo" {
            return Some(Act::Undo);
        }
        (name == "pictures").then(|| Act::Add(arg.split('|').filter(|s| !s.is_empty()).map(std::path::PathBuf::from).collect()))
    }

    /// Its lines in the tests' log: what's picked, and whether the last frame drew the edges; your pictures.
    pub fn edges_log(&self) -> Vec<String> {
        let rim = |k: &str, list: &[&'static str], or: &'static str| list.iter().copied().find(|x| *x == self.store.get(&format!("netherflow.rim{k}"))).unwrap_or(or);
        let own = self.store.get("netherflow.rimcolours") == "Custom";
        vec![format!(
            "   edges {} | edge {} | size {} | rim {} {} {} {} | drawn {}",
            if self.edges_on() { "On" } else { "Off" },
            self.edge_look(),
            self.edge_size(),
            rim("motion", &["Still"], "Music"),
            rim("glow", GLOWS, "Medium"),
            if own { "Custom" } else { "Mood" },
            rim("mix", MIXES, "50/50"),
            self.edges.drawn
        ), self.pictures_log()]
    }

    /// Their place in the frame's drawing, kept as the backdrop is laid (screen.rs): over it, under everything else, as
    /// the page's canvas for them lies.
    pub fn edges_under(&mut self, p: &egui::Painter) {
        self.edges.at = Some(p.add(egui::Shape::Noop));
    }

    /// A frame of the edges (called once everything else is drawn), into their place under it.
    pub fn edges_over(&mut self, _ui: &mut egui::Ui, c: &Cx) {
        let slot = self.edges.at.take();
        self.edges.drawn = false;
        // (with the lyrics as with the cover: while a song is on the player's screen — not home; under a page, faded)
        if !self.edges_on() || self.pl.current.is_none() || self.home {
            self.edges.show = 0.;
            return;
        }
        let step = c.dt / 0.4;
        self.edges.show = if self.page.is_none() { (self.edges.show + step).min(1.) } else { (self.edges.show - step).max(0.) };
        let live = self.flow_live();
        let (bands, slow, last) = self.edges.ring.get_or_insert_with(crate::cover::Ring::new).heard(live.as_ref(), c.dt, self.t);
        let beat = last != self.edges.beat;
        self.edges.beat = last;
        let Some(slot) = slot.filter(|_| self.edges.show > 0.) else { return };
        let rim = self.rim_set(&c.th);
        let size = SIZE_K[SIZES.iter().position(|s| *s == self.edge_size()).unwrap_or(1)];
        let (heard, look) = (looks::Heard { bands: &bands, slow: &slow, beat, kick: c.kick, now: self.flow * 1000., dt: c.dt }, self.edge_look());
        let mut m = looks::draw(&mut self.edges.fx, look, c.s, &c.th, size, &rim, &heard, 1. / c.ppp);
        if self.edges.show < 1. {
            for v in &mut m.vertices {
                v.color = v.color.gamma_multiply(self.edges.show);
            }
        }
        c.p.set(slot, egui::Shape::mesh(m));
        self.edges.drawn = true;
    }

    /// The rows under "Beat on the screen edges" while it's on: the look and the size, then Rim's own (the page's
    /// EDGE_HOOKS.Rim.rows).
    pub fn edges_rows(&self) -> Vec<Row> {
        if !self.edges_on() {
            return Vec::new();
        }
        let row = |label: &'static str, names: &'static [&'static str], cur: &str, note: &str| Row { label, kind: Kind::Seg(names), cur: cur.to_string(), note: note.to_string(), live: true, soon: vec![] };
        let mut out = vec![row("Edge look", LOOKS, self.edge_look(), "How the edges move with the beat."), row("Edge size", SIZES, self.edge_size(), "How far in from the sides it reaches.")];
        if self.edge_look() == "Rim" {
            let got = |k: &str| self.store.get(k).to_string();
            let own = got("netherflow.rimcolours") == "Custom";
            let or = |v: String, list: &[&str], d: &str| if list.contains(&v.as_str()) { v } else { d.to_string() };
            out.push(row("Rim motion", &["Music", "Still"], &or(got("netherflow.rimmotion"), &["Still"], "Music"), "Music: swells with the beat. Still: a steady glow."));
            out.push(row("Rim glow", GLOWS, &or(got("netherflow.rimglow"), GLOWS, "Medium"), "Soft: a faint line of light. Bright: a wash of colour."));
            out.push(row("Rim colours", &["Mood", "Custom"], if own { "Custom" } else { "Mood" }, "Mood: the mood's two colours. Custom: two of your own."));
            if own {
                // (the page's two buttons, each with a glowing dot of its colour: settings.rs draws the dots, rim_dot)
                out.push(row("Your rim colours", &["Primary", "Secondary"], "", ""));
                out.push(row("Rim mix", MIXES, &or(got("netherflow.rimmix"), MIXES, "50/50"), "How much of each colour the rim shows."));
            }
        }
        out
    }

    fn edges_on(&self) -> bool {
        self.store.get("netherflow.edges") == "On"
    }

    fn edge_look(&self) -> &'static str {
        LOOKS.iter().copied().find(|l| *l == self.store.get("netherflow.edgestyle")).unwrap_or("Wave")
    }

    fn edge_size(&self) -> &'static str {
        SIZES.iter().copied().find(|s| *s == self.store.get("netherflow.edgesize")).unwrap_or("Medium")
    }

    /// Rim's choices as kept: its colours your own (Custom) or the mood's as they are on screen.
    fn rim_set(&self, th: &Th) -> looks::RimSet {
        let own = self.store.get("netherflow.rimcolours") == "Custom";
        let col = |k: &str, or| if own { hex(self.store.get(k)).map_or(or, ui::rgb) } else { or };
        looks::RimSet {
            still: self.store.get("netherflow.rimmotion") == "Still",
            glow: GLOWS.iter().position(|g| *g == self.store.get("netherflow.rimglow")).unwrap_or(1),
            a: col("netherflow.rima", th.a),
            b: col("netherflow.rimb", th.b),
            mix: if own { MIX_K[MIXES.iter().position(|m| *m == self.store.get("netherflow.rimmix")).unwrap_or(0)] } else { 0.5 },
        }
    }

    /// Your rim colours' buttons (settings.rs): the colour of each dot — the primary's or the secondary's, as the rim has it.
    pub fn rim_dot(&self, th: &Th, primary: bool) -> egui::Color32 {
        let r = self.rim_set(th);
        if primary { r.a } else { r.b }
    }

    /// Rim's own colour, picked in the app's own picker (picker.rs).
    fn rim_pick(&mut self, primary: bool) {
        let m = self.mood_now();
        let now = hex(self.store.get(if primary { "netherflow.rima" } else { "netherflow.rimb" })).unwrap_or(if primary { m.a } else { m.b });
        self.pick_colour("Your rim colours", now, move |c| crate::Msg::Edges(Msg::Colour(primary, c)));
    }
}
