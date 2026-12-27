// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
//! A smart playlist's page (follow.rs).
use super::*;

impl App {
    pub(super) fn smart_phone(&mut self, id: &'static str) -> Value {
        let Some(&(_, _, name, line)) = crate::follow::LISTS.iter().find(|l| l.0 == id) else { return json!({ "t": "", "blocks": [] }) };
        if self.follow.open.as_ref().is_none_or(|o| o.0 != id) {
            self.follow.open = Some((id, self.smart_list(id).into()));
        }
        let Some((_, songs)) = self.follow.open.take() else { return json!({ "t": name, "blocks": [] }) };
        let mut hero = json!({ "k": "hero", "t": name, "s": format!("{line} | fills itself"), "over": "Smart playlist", "arts": super::super::faces(&songs), "icon": "NOTE" });
        if !songs.is_empty() {
            let (p, s, v) = (self.tap(Act::PlayList(View::Smart(id), 0)), self.tap(Act::ShuffleList(View::Smart(id))), self.tap(Act::Follow(crate::follow::Act::Save)));
            hero["btns"] = json!([{ "t": "Play all", "do": p, "main": true }, btn("Shuffle", "", s), btn("Save to Library", "PLUS", v)]);
        }
        let mut b = vec![hero];
        if songs.is_empty() {
            b.push(empty("NOTE", "Nothing in it right now.", ""));
        }
        let rows: Vec<Value> = songs.iter().map(|t| self.row(t)).collect();
        b.push(json!({ "k": "songs", "rows": rows }));
        self.phone.songs = songs.to_vec();
        self.follow.open = Some((id, songs));
        json!({ "t": name, "kind": "list", "blocks": b })
    }
}
