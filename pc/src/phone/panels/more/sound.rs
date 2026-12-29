//! The Equalizer panel (eq.rs, mood.rs): on/off, presets, the bands, headphones, the rows under the curve.
use super::super::super::*;
use crate::eq::{self, LABELS, PRESETS, ROWS};

impl App {
    /// The player's sound button's own small panel, by it: the few rows changed from song to song (sounds.rs), and the way
    /// to the rest.
    pub(in crate::phone) fn sounds_sheet(&mut self) -> Value {
        let on = self.sounds_on();
        let mut b: Vec<Value> = ROWS
            .iter()
            .filter(|r| crate::sounds::HAS.contains(&r.0))
            .map(|r| json!({ "k": "choice", "t": r.0, "s": if r.0 == "360 sound" { "On headphones." } else { "" }, "cur": self.eq_choice(r.0), "opts": r.1, "do": format!("eqset:{}", r.0) }))
            .collect();
        b.sort_by_key(|v| crate::sounds::HAS.iter().position(|h| v["t"] == **h));
        b.push(json!({ "k": "rows", "items": [{ "icon": "EQ", "t": "All of the sound", "do": "sound:all" }] }));
        json!({ "key": "sound", "by": true, "t": "Sound", "s": if on.is_empty() { crate::phone::or_tv("Tap one to hear it", "Choose one to hear it") } else { &on }, "blocks": b })
    }

    pub(super) fn eq_sheet(&mut self) -> Value {
        let mut b = vec![title("Presets and bands")];
        let now = self.quality_now();
        if !now.is_empty() {
            b.push(text(&format!("Playing now: {now}"), "note"));
        }
        let (on, preset, g) = (self.eq.on, self.eq.preset.clone(), self.eq.g);
        let sw = self.tap(Act::Eq(eq::Act::Switch));
        b.push(json!({ "k": "switch", "t": "Equalizer", "cur": if on { "On" } else { "Off" }, "do": sw }));
        // (the app's presets you keep — Customize's Built-in presets —, then yours — each held: its own menu under them —,
        // then Add: a box for its name, Add and Cancel)
        let shown = self.knob_list("Built-in presets");
        let menu = |p: &str| Act::Eq(eq::Act::Menu(Some(p.to_string())));
        let mut chips: Vec<Value> = PRESETS.iter().filter(|p| shown.contains(&p.0)).map(|p| json!({ "t": p.0, "on": on && preset == p.0, "do": self.tap(Act::Eq(eq::Act::Preset(p.0.to_string()))), "menu": self.tap(menu(p.0)) })).collect();
        let mine = self.eq_mine();
        for m in &mine {
            chips.push(json!({ "t": m.0, "on": on && preset == m.0, "do": self.tap(Act::Eq(eq::Act::Preset(m.0.clone()))), "menu": self.tap(menu(&m.0)) }));
        }
        let (naming, renaming) = (self.eq.naming.clone(), self.eq.renaming.is_some());
        let add = self.tap(Act::Eq(eq::Act::Name(if naming.is_some() { None } else { Some(self.eq_new_name()) })));
        chips.push(json!({ "t": "+ Add", "on": naming.is_some() && !renaming, "do": add }));
        let at = b.len();
        b.push(json!({ "k": "chips", "items": chips }));
        if let Some(name) = self.eq.menu.clone() {
            b.extend(self.eq_menu_blocks(&name, &mine, &shown));
        }
        if let Some(n) = naming {
            b.push(json!({ "k": "input", "id": "eqname", "v": n, "hint": "Name it", "do": "eqname", "live": true, "focus": true }));
            let (word, icon) = if renaming { ("Rename", "CHECK") } else { ("Add", "PLUS") }; // (Rename's box: the same, its button so named)
            b.push(btns(vec![json!({ "t": word, "icon": icon, "do": self.tap(Act::Eq(eq::Act::Keep)), "main": true }), btn("Cancel", "X", self.tap(Act::Eq(eq::Act::Name(None))))]));
        }
        if self.experimental() {
            // (its page has little room: what's asked first, then the presets, what's playing under them — Spread.kt)
            let presets = b.remove(at);
            b.push(presets);
            if !now.is_empty() {
                let note = b.remove(1);
                b.push(note);
            }
        }
        if !mine.is_empty() {
            b.push(text(crate::phone::or_tv("Hold a preset for more.", "Hold OK on a preset for more."), "note"));
        }
        let bands: Vec<Value> = LABELS.iter().zip(g).map(|(t, v)| json!({ "t": t, "v": v })).collect();
        b.push(json!({ "k": "eq", "bands": bands, "from": -12, "to": 12, "do": "eqb" }));
        // the headphones' correction
        b.push(title("Headphones"));
        let hp = self.store.json("netherflow.hp").clone();
        let has = hp["filters"].as_array().is_some_and(|f| !f.is_empty());
        let (name, what) = if has {
            (hp["name"].as_str().unwrap_or("").to_string(), format!("measured by {} | {} | preamp {} dB", hp["by"].as_str().unwrap_or(""), crate::ui::many(hp["filters"].as_array().map_or(0, Vec::len), "filter"), hp["pre"].as_f64().unwrap_or(0.)))
        } else {
            ("None".into(), "Evens out your headphones' own sound (AutoEQ)".into())
        };
        b.push(json!({ "k": "rows", "items": [{ "t": name, "s": what, "icon": "SPEAKER" }] }));
        let (open, off) = (self.tap(Act::Eq(eq::Act::HpOpen)), self.tap(Act::Eq(eq::Act::HpOff)));
        let mut bt = vec![btn(if self.eq.hp_open { "Close" } else if has { "Change" } else { "Pick yours" }, "FIND", open)];
        if has {
            bt.push(btn("Off", "X", off));
        }
        b.push(btns(bt));
        if has {
            b.push(json!({ "k": "slider", "t": "Correction strength", "s": "Lower it if it's too strong.", "v": (self.hp_strength() * 100.).round(), "from": 0, "to": 100, "step": 1, "unit": "%", "do": "eqset:Correction strength" }));
        }
        if self.eq.hp_open {
            self.hp_ask_index();
            let list = self.hp_list();
            let note = match (&self.eq.hp_note, &self.eq.hp_index) {
                (Some(n), _) => n.clone(),
                (None, Some(Ok(all))) if self.eq.hp_q.trim().is_empty() => format!("{} headphones. Type yours, star it to keep it here.", eq::grouped(all.len())),
                (None, Some(Ok(_))) => (if list.is_empty() { "None of that name. Try just the model (WH-1000XM4, HD 600)." } else { "" }).to_string(),
                (None, Some(Err(_))) if !crate::net::on() => "You're offline: the list needs the internet.".into(),
                (None, Some(Err(_))) => "The list didn't load: try again soon.".into(),
                (None, None) => "Loading the list…".into(),
            };
            b.push(json!({ "k": "input", "id": "hpq", "v": self.eq.hp_q, "hint": "Your headphones", "do": "hpq:", "live": true, "icon": "FIND" }));
            if !note.is_empty() {
                b.push(text(&note, "note"));
            }
            let favs = self.hp_favs();
            let rows: Vec<Value> = list
                .into_iter()
                .take(40)
                .map(|m| {
                    let star = favs.iter().any(|f| f.0 == m.0);
                    json!({ "t": m.0.clone(), "s": m.2.clone(), "x": if star { "★" } else { "" }, "do": self.tap(Act::Eq(eq::Act::HpPick(m.clone()))), "menu": self.tap(Act::Eq(eq::Act::HpStar(m))) })
                })
                .collect();
            b.push(json!({ "k": "rows", "items": rows }));
        }
        // the rows under the curve, each its choices
        b.push(title("Sound"));
        let knobs = self.tune_knobs();
        for r in ROWS.iter().filter(|r| r.0 != "Feel the bass" || !crate::phone::tv()) {
            let mut note = r.2.to_string();
            let (mut name, mut opts) = (r.0, r.1.to_vec());
            match r.0 {
                // (no controller on a phone: its own motor — Phone.kt)
                "Feel the bass" => (name, note) = ("MobiVib", "Feel the music: your phone pulses with every beat.".into()),
                "Quality" => {
                    opts.insert(1, "Auto");
                    note = format!("Auto: Best on Wi-Fi, Normal on mobile data. {note}");
                }
                "Drift off" => note += &self.mood_left(),
                "By style" => note += &self.style_note(), // (the preset it put on for the song playing, and why)
                "Crossfeed" | "Singer close" if self.eq_choice("360 sound") != "Off" => note += " Not with 360 sound on.",
                "Crossfeed" if self.eq_choice("Singer close") != "Off" => note += " Not with Singer close on.",
                _ => {}
            }
            let cur = self.eq_row(r.0).unwrap_or_default();
            b.push(json!({ "k": "choice", "t": name, "s": note, "cur": cur, "opts": opts, "do": format!("eqset:{}", r.0) }));
            // (Your own: its minutes, or its hour and minute — − and +)
            if cur == crate::mood::OWN {
                let (mins, at) = self.mood_own();
                let step = |t: &str, v: f64, from: u32, to: u32, unit: &str, w: &str| json!({ "k": "step", "t": t, "v": v, "from": from, "to": to, "step": 1, "unit": unit, "do": format!("eqown:{w}") });
                if r.0 == "Drift off" {
                    b.push(step("Minutes", mins.round(), 1, 600, " min", "drift"));
                } else {
                    b.push(step("Hour", (at / 60) as f64, 0, 23, "", "wakeh"));
                    b.push(step("Minute", (at % 60) as f64, 0, 59, "", "wakem"));
                }
            }
            if r.0 == "Audio profile" {
                for (k, v) in &knobs {
                    let m = if k.unit == "%" { 100. } else { 1. }; // (a % knob is kept as 0..1)
                    b.push(json!({ "k": "slider", "t": k.name, "v": v * m, "from": k.lo * m, "to": k.hi * m, "step": k.step * m, "unit": k.unit, "do": format!("tune:{}", k.key) }));
                }
            }
        }
        json!({ "key": "eq", "t": "Equalizer", "full": true, "tabs": true, "find": "Find a preset or band", "at": self.phone.group, "blocks": b })
    }

    // a preset's own menu (held), under the presets: its name, then yours' Rename, Move earlier, Move later, Share as a
    // code, Remove — the app's one's Hide —, and Close (one gone: none)
    fn eq_menu_blocks(&mut self, name: &str, mine: &[(String, [f32; 10])], shown: &[&str]) -> Vec<Value> {
        let n = name.to_string();
        let tap = |s: &mut Self, t: &str, a: eq::Act| link(t, s.tap(Act::Eq(a)));
        let mut items = match mine.iter().position(|m| m.0 == name) {
            Some(i) => {
                let mut v = vec![tap(self, "Rename", eq::Act::Rename(n.clone()))];
                if i > 0 {
                    v.push(tap(self, "Move earlier", eq::Act::Move(n.clone(), true)));
                }
                if i + 1 < mine.len() {
                    v.push(tap(self, "Move later", eq::Act::Move(n.clone(), false)));
                }
                v.push(tap(self, "Share as a code", eq::Act::Share(n.clone())));
                v.push(json!({ "t": "Remove", "do": self.tap(Act::Eq(eq::Act::Remove(n.clone()))), "go": true, "bad": true }));
                v
            }
            None if shown.contains(&name) => vec![tap(self, "Hide", eq::Act::Hide(n.clone()))],
            None => return vec![],
        };
        items.push(tap(self, "Close", eq::Act::Menu(None)));
        vec![text(name, "kick"), btns(items)]
    }

    pub(super) fn sound_word(&mut self, ctx: &egui::Context, name: &str, arg: &str) -> bool {
        match name {
            // (a band moved and let go: "<i>:<dB>")
            "eqb" => {
                if let Some((i, db)) = arg.split_once(':').and_then(|(i, d)| Some((i.parse().ok()?, d.parse().ok()?))) {
                    self.act(ctx, Act::Eq(eq::Act::Band(i, db, true)));
                }
            }
            // (an Audio profile slider: "<key>=<value>", as shown)
            "tune" => {
                if let Some((k, v)) = arg.split_once('=') {
                    let pct = netherflow_sound::mood::knobs(self.eq_choice("Audio profile")).iter().any(|n| n.key == k && n.unit == "%");
                    if let Ok(x) = v.parse::<f64>() {
                        self.eq_set(ctx, eq::TUNE, &format!("{k}={}", if pct { x / 100. } else { x }));
                    }
                }
            }
            "hpq" => {
                self.eq.hp_q = arg.trim_start_matches('=').to_string();
            }
            // (Drift off's or Wake up's own: "drift=25", "wakeh=6", "wakem=47")
            "eqown" => {
                let (k, n) = arg.split_once('=').map_or((arg, 0), |(k, n)| (k, n.parse::<u32>().unwrap_or(0)));
                let at = self.mood_own().1;
                let (label, v) = match k {
                    "drift" => ("Drift off", format!("{} min", n.clamp(1, 600))),
                    "wakeh" => ("Wake up", crate::mood::hhmm(n.min(23) * 60 + at % 60)),
                    _ => ("Wake up", crate::mood::hhmm(at / 60 * 60 + n.min(59))),
                };
                self.eq_set(ctx, label, &format!("{} {v}", crate::mood::OWN));
            }
            // (Add's name, as it's typed)
            "eqname" => {
                if self.eq.naming.is_some() {
                    self.act(ctx, Act::Eq(eq::Act::Name(Some(arg.trim_start_matches('=').to_string()))));
                }
            }
            _ => return false,
        }
        true
    }
}
