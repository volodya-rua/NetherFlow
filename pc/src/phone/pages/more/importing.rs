// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
//! Import (bridge.rs): a link pasted, made a playlist.
use super::*;
use crate::bridge::Act as BAct;

impl App {
    pub(super) fn import_phone(&mut self) -> Value {
        let stat = if self.bridge.stat.is_empty() { crate::bridge::more::LINE } else { self.bridge.stat.as_str() }.to_string();
        let mut b = vec![json!({ "k": "input", "id": "import", "v": self.bridge.q, "hint": "Paste a link", "go": "Import", "do": "import:", "icon": "IMPORT" })];
        match stat.strip_prefix('●') {
            Some(w) => b.push(json!({ "k": "busy", "t": w.trim() })),
            None => b.push(text(&stat, "note")),
        }
        b.push(text("Its songs become a playlist in your Library.", "note"));
        b.push(json!({ "k": "chips", "items": [{ "t": "Open a file", "do": self.tap(Act::Bridge(BAct::More(crate::bridge::more::Do::Pick))) }] }));
        json!({ "key": "import", "t": "Import", "kind": "list", "blocks": b })
    }

    pub(super) fn import_do(&mut self, ctx: &egui::Context, word: &str) -> bool {
        let Some(q) = word.strip_prefix("import:") else { return false };
        let q = q.strip_prefix('=').unwrap_or(q).trim().to_string();
        self.bridge.q = q.clone();
        if !q.is_empty() {
            self.act(ctx, Act::Bridge(BAct::Import(q)));
        }
        true
    }
}
