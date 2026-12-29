//! Play on a TV (cast.rs), Sync (sync.rs) and Sing's bar (sing.rs), as sheets.
use super::super::super::*;
use crate::{cast, sing, sync};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

// Sing's bar's sheet: opened by the word "singbar" while Sing's on
static SING: AtomicBool = AtomicBool::new(false);

impl App {
    pub(super) fn cast_sheet(&mut self) -> Value {
        let (rows, note, looking) = self.cast_rows();
        let items: Vec<Value> = rows
            .into_iter()
            .map(|(name, sub, lit, a)| json!({ "icon": if lit { "CHECK" } else { "CAST" }, "t": name.replace("This computer", crate::phone::or_tv("This phone", "This TV")), "x": sub, "main": lit, "do": self.tap(Act::Cast(a)) }))
            .collect();
        let mut b = vec![json!({ "k": "rows", "items": items })];
        let note = note.replace("this computer", crate::phone::or_tv("this phone", "this TV"));
        if looking {
            b.push(json!({ "k": "busy", "t": note.trim_end_matches('…') }));
        } else {
            b.push(text(&note, "note"));
            b.push(btns(vec![btn("Look again", "FIND", self.tap(Act::Cast(cast::Act::Look)))]));
        }
        json!({ "key": "cast", "t": "Play on", "blocks": b })
    }

    pub(super) fn sync_sheet(&mut self) -> Value {
        let (on, say, sure) = self.sync_phone();
        let twice = |k: u8, ask: &'static str, words: &'static str| if sure == k { ask } else { words };
        let mut b = vec![title("Everywhere")];
        let line = on.as_ref().map_or("Your library on all your devices".to_string(), |o| format!("On | {}", o.2));
        match on {
            None => {
                b.push(text("Your library on all your devices, sent encrypted. No account.", "note"));
                let mut l = vec![json!({ "t": "Turn on", "icon": "PLUS", "do": self.tap(Act::Libsync(sync::Act::On(None))), "main": true })];
                if !crate::phone::tv() {
                    l.push(btn("Scan a code", "QR", self.tap(Act::Libsync(sync::Act::Scan))));
                }
                b.push(btns(l));
                b.push(json!({ "k": "input", "id": "synccode", "v": "", "hint": "Or type its code", "go": "Join", "do": "sync:join" }));
                if !say.is_empty() {
                    b.push(text(&say, "note"));
                }
            }
            Some((code, qr, status)) => {
                b.push(json!({ "k": "qr", "v": qr }));
                b.push(json!({ "k": "code", "t": code, "do": "synccopy" }));
                b.push(text("On your other devices: Settings > Sync, then scan or type this.", "note"));
                b.push(btns(vec![
                    json!({ "t": "Sync now", "icon": "REPEAT", "do": self.tap(Act::Libsync(sync::Act::Now)), "main": true }),
                    btn(twice(1, crate::phone::or_tv("Tap again: the old code stops", "Press again: the old code stops"), "New code"), "PLUS", self.tap(Act::Libsync(sync::Act::NewCode))),
                    btn(twice(2, crate::phone::or_tv("Tap again to stop here", "Press again to stop here"), "Turn off"), "X", self.tap(Act::Libsync(sync::Act::Off))),
                    json!({ "t": twice(3, crate::phone::or_tv("Tap again: off everywhere", "Press again: off everywhere"), "Delete everywhere"), "icon": "X", "do": self.tap(Act::Libsync(sync::Act::Delete)), "bad": true }),
                ]));
                b.push(text(&status, "note"));
            }
        }
        json!({ "key": "sync", "t": "Sync", "word": "Everywhere", "line": line, "blocks": b })
    }

    /// Sing's bar: its sheet, while it's been asked for and Sing's on.
    pub(super) fn sing_sheet(&mut self) -> Option<Value> {
        if !self.sing.on {
            SING.store(false, Relaxed);
        }
        if !SING.load(Relaxed) {
            return None;
        }
        let (voice, ai, get) = self.sing_view();
        let (off, get) = (self.tap(Act::Sing(sing::Act::Set(false))), get.map(|g| (g, self.tap(Act::Sing(sing::Act::Get)))));
        let (words, go) = get.unwrap_or_default();
        Some(json!({ "key": "sing", "bar": true, "blocks": [{ "k": "sing", "v": voice, "s": ai, "x": words, "do": go, "go": off }] }))
    }

    pub(super) fn devices_word(&mut self, ctx: &egui::Context, name: &str, arg: &str) -> bool {
        match name {
            "singbar" => {
                // (Sing turned on, as the computer's button does, and its bar up)
                if !self.sing.on {
                    self.act(ctx, Act::Sing(sing::Act::Set(true)));
                }
                SING.store(true, Relaxed);
            }
            "singv" => {
                if let Ok(v) = arg.parse::<f64>() {
                    self.act(ctx, Act::Sing(sing::Act::Voice(v)));
                }
            }
            // (the code handed to the phone's own Share, as the share sheet's Copy link does)
            "synccopy" => {
                if let Some((code, ..)) = self.sync_phone().0 {
                    #[cfg(target_os = "android")]
                    crate::android::to_kotlin("share", &code);
                    self.say(format!("Code: {code}"));
                }
            }
            _ => return false,
        }
        true
    }

    pub(super) fn devices_shut(&mut self) -> bool {
        SING.swap(false, Relaxed)
    }

    /// Sing's bar closed: another page opened (phone.rs's phone_path).
    pub(crate) fn sing_bar_shut(&self) {
        SING.store(false, Relaxed);
    }
}
