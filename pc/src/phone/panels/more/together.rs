//! Listen together (people.rs), its requests (knock.rs), the share sheet (people/share.rs), Mix with a friend (collab.rs).
use super::super::super::*;
use crate::people::{self, share, together::{self, Role}};

impl App {
    pub(super) fn together_sheet(&mut self) -> Value {
        let (role, code, name) = (self.people.tg.role, self.people.tg.code.clone(), self.people.tg.name.clone());
        let mut b = Vec::new();
        if role == Role::Off {
            b.push(text(&format!("Up to {} people hear the same song at once.", together::TG_MAX), "note"));
            b.push(json!({ "k": "input", "id": "tgname", "v": name, "hint": "Your name", "do": "tg:name" }));
            let go = self.tap(Act::People(people::Act::TgStart(None)));
            b.push(btns(vec![json!({ "t": "Start a session", "icon": "TOGETHER", "do": go, "main": true })]));
            b.push(title("Have a code?"));
            b.push(json!({ "k": "input", "id": "tgcode", "v": self.people.tg.code_in, "hint": "Code (XXX-XXX-XXX)", "go": "Join", "do": "tg:join" }));
        } else {
            if role == Role::Host {
                b.push(json!({ "k": "qr", "v": format!("{}t.{code}", share::SHARE_URL) }));
                b.push(json!({ "k": "code", "t": together::show(&code), "do": self.tap(Act::People(people::Act::TgCopy)) }));
                b.push(text("Friends scan this in NetherFlow, or type the code.", "note"));
            } else {
                let host = self.people.tg.host.is_empty();
                b.push(text(if host { "Joining…" } else { "You're in. A song you pick plays next for everyone." }, "note"));
            }
            let tg = &self.people.tg;
            b.push(title(&format!("Listening | {} of {}", tg.members.len(), together::TG_MAX)));
            let started = if role == Role::Host { &tg.me } else { &tg.host };
            let rows: Vec<Value> = tg.members.iter().map(|m| json!({ "t": format!("{}{}", m.name, if m.id == tg.me { " (you)" } else { "" }), "x": if &m.id == started { "started it" } else { "" } })).collect();
            b.push(json!({ "k": "rows", "items": rows }));
            let react: Vec<Value> = self.tg_reacts().into_iter().enumerate().map(|(i, e)| btn(&e, "", self.tap(Act::People(people::Act::TgReact(i))))).collect();
            b.push(btns(react));
            b.push(title("Your emojis"));
            let mine = self.tg_reacts();
            let pick: Vec<Value> = together::PICK.iter().map(|e| json!({ "t": e, "on": mine.iter().any(|m| m == e), "do": self.tap(Act::People(people::Act::TgEmoji(e.to_string()))) })).collect();
            b.push(json!({ "k": "chips", "items": pick }));
            let leave = self.tap(Act::People(people::Act::TgLeave));
            b.push(btns(vec![json!({ "t": if role == Role::Host { "End the session" } else { "Leave" }, "icon": "X", "do": leave, "bad": true })]));
        }
        if !self.people.tg.status.is_empty() {
            b.push(text(&self.people.tg.status, "note"));
        }
        let (word, line) = match role {
            Role::Off => ("Together".to_string(), format!("Up to {} people hear the same song", together::TG_MAX)),
            _ => (together::show(&code), format!("{} of {} listening", self.people.tg.members.len(), together::TG_MAX)),
        };
        json!({ "key": "together", "t": "Listen together", "word": word, "line": line, "blocks": b })
    }

    /// The things Listen together and sharing open over everything: a request, the share sheet, Mix with a friend's name.
    pub(super) fn together_over(&mut self) -> Option<Value> {
        if let Some((t, line, bt)) = self.knock_ask() {
            let items: Vec<Value> = bt.into_iter().rev().enumerate().map(|(i, (w, a))| json!({ "t": w, "do": self.tap(Act::People(a)), "main": i == 0 })).collect();
            return Some(json!({ "key": "knock", "t": t, "s": "Listen together", "box": true, "blocks": [text(&line, "body"), btns(items)] }));
        }
        if let Some((v, _)) = self.collab.ask.clone() {
            return Some(json!({ "key": "blend", "t": "Mix with a friend", "box": true, "blocks": [{ "k": "input", "id": "blend", "v": v, "hint": "Your name (so they know it's you)", "go": "Make my link", "do": "blend:" }] }));
        }
        let sh = self.people.sheet.as_ref().map(|s| (s.name.clone(), s.link.clone(), s.n, s.total, s.ours, s.sure, s.stopping))?;
        let (name, link, n, total, ours, sure, stopping) = sh;
        let note = if matches!(share::kind(&link), Some(share::Kind::Collab(_))) { crate::collab::INVITE.to_string() } else if n < total { format!("The code holds {} of {} songs; the link has them all.", n, total) } else { format!("{}. Scan it, or paste the link in NetherFlow's search.", crate::ui::many(total, "song")) };
        let stop = if stopping { "Stopping…" } else if self.t < sure { crate::phone::or_tv("Tap again: the link stops opening", "Press again: the link stops opening") } else { "Stop sharing" };
        let mut items = vec![json!({ "t": "Copy link", "icon": "QR", "do": self.tap(Act::People(people::Act::SheetCopy)), "main": true })];
        if ours {
            items.push(json!({ "t": stop, "icon": "X", "do": self.tap(Act::People(people::Act::SheetStop)), "bad": true }));
        }
        Some(json!({ "key": "share", "t": name, "s": "Share playlist", "blocks": [{ "k": "qr", "v": link }, text(&note, "note"), btns(items)] }))
    }

    pub(super) fn together_word(&mut self, ctx: &egui::Context, name: &str, arg: &str) -> bool {
        match (name, arg.strip_prefix('=')) {
            // (Mix with a friend's name typed; "blend" alone is Explore's own button)
            ("blend", Some(n)) => self.act(ctx, Act::Collab(crate::collab::Act::BlendName(Some(n.to_string())))),
            _ => return false,
        }
        true
    }

    /// Back on the sheet or box above: closed (true), else false.
    pub(super) fn together_shut(&mut self, ctx: &egui::Context) -> bool {
        if let Some((_, bt)) = self.knock_ask().map(|(t, _, b)| (t, b)) {
            self.act(ctx, Act::People(bt[0].1.clone()));
        } else if self.collab.ask.is_some() {
            self.act(ctx, Act::Collab(crate::collab::Act::BlendName(None)));
        } else if self.people.sheet.is_some() {
            self.act(ctx, Act::People(people::Act::SheetClose));
        } else {
            return false;
        }
        true
    }
}
