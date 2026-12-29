//! Settings' own boxes and pages: presets, the Gallery, the voice's question, Make a story, your colours.
use super::super::super::*;
use crate::{gallery, presets, story, voice};

impl App {
    /// Voice control: what's being heard, its question — over whatever's open. (Drive mode shows what's heard in its page.)
    pub(super) fn voice_box(&mut self) -> Option<Value> {
        let (heard, ask) = self.voice_phone();
        if ask.is_none() && (heard.is_none() || self.driving()) {
            return None;
        }
        let mut b = Vec::new();
        if let Some((said, hint)) = heard {
            b.push(text_big(&said));
            if !hint.is_empty() {
                b.push(text(&hint, "note"));
            }
        }
        let mut kick = "Voice control";
        if let Some((k, words, buttons)) = ask {
            kick = k;
            b.push(text(&words, "body"));
            let items: Vec<Value> = buttons.iter().rev().enumerate().map(|(i, (w, v, _))| json!({ "t": w, "do": self.tap(Act::Voice(voice::Act::Answer(v.to_string()))), "main": i == 0 })).collect();
            b.push(btns(items.into_iter().rev().collect()));
        } else if self.voice_busy() {
            b.push(btns(vec![btn("Stop", "X", self.tap(Act::Voice(voice::Act::Off)))]));
        }
        Some(json!({ "key": "voice", "t": kick, "box": true, "blocks": b }))
    }

    pub(super) fn boxes_over(&mut self) -> Option<Value> {
        if let Some(s) = self.presets_shown() {
            return Some(self.presets_sheet(s));
        }
        if let Some(g) = self.gallery_shown() {
            return Some(self.gallery_sheet(g));
        }
        if self.story_shown().is_some() {
            self.story_tick();
            return self.story_shown().map(|s| self.story_sheet(s));
        }
        if let Some((name, now)) = self.picker_phone() {
            let b = vec![json!({ "k": "colour", "t": name, "v": now, "do": "col" }), btns(vec![json!({ "t": "Done", "icon": "CHECK", "do": "col:done", "main": true }), btn("Cancel", "X", "col:cancel".into())])];
            return Some(json!({ "key": "colour", "t": name, "blocks": b }));
        }
        None
    }

    fn presets_sheet(&mut self, s: presets::Shown) -> Value {
        let mut b = Vec::new();
        let close = self.tap(Act::Presets(presets::Act::Close));
        match s {
            presets::Shown::Share { ticks, counts, name, code, fixed, note, copied, save } => {
                b.push(text(&note, "note"));
                if code.is_empty() {
                    let items: Vec<Value> = presets::GROUPS.iter().enumerate().filter(|(_, g)| g.0 != "Island").map(|(g, grp)| json!({ "t": grp.0, "s": presets::ABOUT[g].replace(", cursor", ""), "x": format!("{} {}", counts[g], if counts[g] == 1 { "setting" } else { "settings" }), "on": ticks[g], "do": self.tap(Act::Presets(presets::Act::Tick(g))) })).collect();
                    b.push(json!({ "k": "rows", "items": items }));
                    // (Add's: the name kept as it's typed, then Add keeps what's ticked as a new preset)
                    b.push(json!({ "k": "input", "id": "pname", "v": name, "hint": if save { "Name it" } else { "Name it (optional)" }, "do": "pname", "live": save }));
                    b.push(btns(vec![if save {
                        json!({ "t": "Add", "icon": "PLUS", "do": self.tap(Act::Presets(presets::Act::Save)), "main": ticks.iter().any(|t| *t) })
                    } else {
                        json!({ "t": "Make code", "icon": "QR", "do": self.tap(Act::Presets(presets::Act::Make)), "main": ticks.iter().any(|t| *t) })
                    }]));
                } else {
                    b.push(json!({ "k": "code", "t": code, "do": self.tap(Act::Presets(presets::Act::Copy)) }));
                    b.push(text(if copied { "Copied" } else { "Others add it in Settings > Presets > Add a code" }, "note"));
                    let mut items = vec![json!({ "t": "Copy", "icon": "QR", "do": self.tap(Act::Presets(presets::Act::Copy)), "main": true })];
                    if fixed.is_none() {
                        items.push(btn("Change", "BACK", self.tap(Act::Presets(presets::Act::Change))));
                    }
                    b.push(btns(items));
                }
                let t = if save { "Add a preset".to_string() } else { fixed.map_or("Share your settings".to_string(), |f| format!("Share \u{201c}{f}\u{201d}")) };
                json!({ "key": if save { "presets-new" } else { "presets-share" }, "t": t, "blocks": b })
            }
            presets::Shown::Add { msg, good, text: typed } => {
                b.push(text("Paste a code someone shared: it becomes a new preset. Only settings come with it.", "note"));
                b.push(json!({ "k": "input", "id": "pcode", "v": typed, "hint": "NF1-…", "do": "pcode", "live": true, "lines": 4 }));
                b.push(text(&msg, if good { "body" } else { "note" }));
                if good {
                    b.push(btns(vec![json!({ "t": "Add and use now", "icon": "CHECK", "do": self.tap(Act::Presets(presets::Act::Add(true))), "main": true }), btn("Add as a preset", "PLUS", self.tap(Act::Presets(presets::Act::Add(false))))]));
                }
                json!({ "key": "presets-add", "t": "Add a code", "blocks": b })
            }
            presets::Shown::List { items, name, room } => {
                if items.is_empty() {
                    b.push(empty("NOTE", "None yet", "Save your settings below, or add a shared code."));
                }
                for (i, (n, about, before, sure)) in items.into_iter().enumerate() {
                    b.push(json!({ "k": "rows", "items": [{ "t": n, "s": about, "x": if before { "To go back" } else { "" }, "do": self.tap(Act::Presets(presets::Act::Use(i))) }] }));
                    b.push(btns(vec![btn("Use", "PLAY", self.tap(Act::Presets(presets::Act::Use(i)))), btn("Share", "QR", self.tap(Act::Presets(presets::Act::Share(i)))), json!({ "t": if sure { "Sure?" } else { "Delete" }, "icon": "X", "do": self.tap(Act::Presets(presets::Act::Delete(i))), "bad": true })]));
                }
                b.push(title("Save my settings as a preset"));
                b.push(json!({ "k": "input", "id": "pname", "v": name, "hint": "Name it, or leave it to the date", "do": "pname" }));
                if room {
                    b.push(btns(vec![json!({ "t": "Save", "icon": "DOWN", "do": self.tap(Act::Presets(presets::Act::Save)), "main": true })]));
                }
                json!({ "key": "presets-list", "t": "Your presets", "blocks": b })
            }
        }
        .as_object()
        .map(|o| {
            let mut o = o.clone();
            o.insert("close".into(), close.into());
            Value::Object(o)
        })
        .unwrap_or(Value::Null)
    }

    fn gallery_sheet(&mut self, g: gallery::Shown) -> Value {
        let mut b = Vec::new();
        if let Some((name, text_)) = g.licence {
            b.push(text(text_.as_deref().unwrap_or("Looking\u{2026}"), "body"));
            return json!({ "key": "gallery-licence", "t": format!("{name}: licence"), "full": true, "deep": true, "blocks": b });
        }
        let chips: Vec<Value> = g.tabs.iter().enumerate().filter(|(_, t)| **t != "Island").map(|(i, t)| json!({ "t": t, "on": i == g.tab, "do": self.tap(Act::Gallery(gallery::Act::Open(i))) })).collect();
        b.push(json!({ "k": "chips", "items": chips }));
        if let Some((big, small)) = g.empty {
            b.push(empty("FIND", big, &small));
        }
        let items: Vec<Value> = g
            .cards
            .into_iter()
            .map(|c| {
                let sub = match c.busy {
                    Some(f) => format!("{:.0} % | Stop", f * 100.),
                    None => format!("{} | {}{}", c.what, c.size, if c.has { " | On this device" } else { "" }),
                };
                let mut j = json!({ "t": c.name, "s": sub, "do": self.tap(Act::Gallery(gallery::Act::Get(c.path.clone()))) });
                match &c.pic {
                    Some(u) => j["art"] = pic(u).into(),
                    None => j["icon"] = if c.font { "BOOK" } else { "NOTE" }.into(),
                }
                if c.has && c.busy.is_none() {
                    j["menu"] = self.tap(Act::Gallery(gallery::Act::Del(c.path.clone()))).into(); // (held: Delete)
                } else if c.licence {
                    j["menu"] = self.tap(Act::Gallery(gallery::Act::Licence(c.path.clone()))).into();
                }
                j
            })
            .collect();
        if !items.is_empty() {
            b.push(json!({ "k": "grid", "items": items }));
            b.push(text(crate::phone::or_tv("Tap to use. Hold to delete or read its licence.", "OK: used. OK held: delete it, or read its licence."), "note"));
        }
        json!({ "key": "gallery", "t": "Gallery", "full": true, "blocks": b })
    }

    fn story_sheet(&mut self, s: story::Shown) -> Value {
        let mut b = vec![text(&s.song, "kick")];
        if !s.loaded {
            b.push(json!({ "k": "busy", "t": "Getting the song\u{2026}" }));
            return json!({ "key": "story", "t": "Your story", "full": true, "blocks": b });
        }
        match crate::phone::story_now() {
            Some((n, wide)) => b.push(json!({ "k": "picture", "art": format!("\nstory:{n}"), "v": wide, "n": 330 })),
            None => b.push(json!({ "k": "busy", "t": "Making its picture\u{2026}" })),
        }
        b.push(title("Clip"));
        b.push(json!({ "k": "slider", "t": "From", "s": format!("{} s long", (s.to - s.from).round()), "v": s.from.round(), "from": 0, "to": s.len.floor(), "step": 1, "unit": "s", "do": "storyclip:from" }));
        b.push(json!({ "k": "slider", "t": "To", "v": s.to.round(), "from": 0, "to": s.len.ceil(), "step": 1, "unit": "s", "do": "storyclip:to" }));
        let mut at = "";
        for r in s.rows {
            if r.section != at {
                at = r.section;
                b.push(title(at));
            }
            if r.on {
                b.push(json!({ "k": "choice", "t": r.label, "cur": r.cur, "opts": r.choices, "do": format!("storyset:{}", r.name) }));
            }
            if r.name == "Background" {
                if let Some(c) = &s.colour {
                    b.push(json!({ "k": "colour", "t": "Colour", "v": crate::moods::hex_of(c).unwrap_or(0), "do": "storycol" }));
                }
                b.push(json!({ "k": "slider", "t": "Dim", "v": s.dim, "from": 0, "to": 80, "step": 1, "unit": " %", "do": "storyset:Dim" }));
                b.push(json!({ "k": "slider", "t": "Blur", "v": s.blur, "from": 0, "to": 100, "step": 1, "unit": "", "do": "storyset:Blur" }));
            }
        }
        if let Some(p) = s.video {
            b.push(json!({ "k": "meter", "t": s.note, "v": p as f64 / 100. }));
        } else if !s.note.is_empty() {
            b.push(text(&s.note, "note"));
        }
        let (pic, vid) = (self.tap(Act::Story(story::Act::Picture)), self.tap(Act::Story(story::Act::Video)));
        b.push(btns(vec![json!({ "t": "Save picture", "icon": "DOWN", "do": pic, "main": true }), btn("Save video", "DOWN", vid)]));
        json!({ "key": "story", "t": "Your story", "full": true, "blocks": b })
    }

    pub(super) fn boxes_word(&mut self, ctx: &egui::Context, name: &str, arg: &str) -> bool {
        let v = arg.trim_start_matches('=');
        match name {
            "pname" => self.act(ctx, Act::Presets(presets::Act::Name(v.to_string()))),
            "pcode" => self.act(ctx, Act::Presets(presets::Act::Text(v.to_string()))),
            // (a colour of the picker's: "=<0xRRGGBB as a number, or #rrggbb>"; ":done" keeps it, ":cancel" puts it back)
            "col" => match arg {
                ":done" | "done" => self.picker_phone_set(None, true),
                ":cancel" | "cancel" => self.picker_phone_set(None, false),
                _ => {
                    if let Some(x) = if let Some(h) = v.strip_prefix('#') { u32::from_str_radix(h, 16).ok() } else { v.parse::<u32>().ok() } {
                        self.picker_phone_set(Some(x & 0xffffff), true);
                    }
                }
            },
            "storyclip" => {
                if let Some((k, x)) = arg.split_once('=') {
                    if let Ok(x) = x.parse::<f64>() {
                        self.act(ctx, Act::Story(story::Act::Clip(if k == "from" { Some(x) } else { None }, if k == "to" { Some(x) } else { None })));
                    }
                }
            }
            "storyset" => {
                if let Some((k, x)) = arg.split_once('=') {
                    self.act(ctx, Act::Story(story::Act::Set(k.to_string(), x.to_string())));
                }
            }
            "storycol" => {
                if let Some(x) = if let Some(h) = v.strip_prefix('#') { u32::from_str_radix(h, 16).ok() } else { v.parse::<u32>().ok() } {
                    self.act(ctx, Act::Story(story::Act::Set("Colour".into(), format!("#{:06X}", x & 0xffffff))));
                }
            }
            _ => return false,
        }
        true
    }

    /// Back on one of these: closed (true).
    pub(super) fn boxes_shut(&mut self, ctx: &egui::Context) -> bool {
        if self.presets_shown().is_some() {
            self.act(ctx, Act::Presets(presets::Act::Close));
        } else if self.gallery_back() {
        } else if self.story_shown().is_some() {
            self.act(ctx, Act::Story(story::Act::Close));
        } else if self.picker_phone().is_some() {
            self.picker_phone_set(None, false);
        } else {
            return false;
        }
        true
    }
}

fn text_big(t: &str) -> Value {
    text(t, "big")
}
