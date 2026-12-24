// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
//! Podcasts, audiobooks, live concerts and radio (shows.rs), and a show's own page.
use super::*;
use crate::shows::{self, Act as SAct, Block, Card, Kind};

impl App {
    fn show_card(&mut self, c: Card) -> Value {
        let i = icon(c.pic.icon);
        let mut j = json!({ "t": c.name, "s": c.sub, "icon": if i.is_empty() { "NOTE" } else { i }, "do": self.tap(Act::Shows(c.act)) });
        if !c.pic.art.is_empty() {
            j["art"] = pic(&c.pic.art).into();
        }
        j
    }

    // an episode, a chapter, a concert's song: its show's list plays from it; how far it's been heard is said and given as `p`
    fn ep_rows(&mut self, eps: &std::sync::Arc<Vec<shows::Ep>>) -> Value {
        let year = shows::this_year();
        let rows: Vec<Value> = eps.iter().enumerate().map(|(i, e)| {
            let (pos, total) = (self.ep_pos(&e.t.id), e.t.dur);
            let left = if pos < 0. { "played".to_string() } else if pos > 0. && total > 0. { format!("{} min left", ((total - pos) / 60.).round().max(1.)) } else { String::new() };
            let mut r = self.row_of(&e.t, Act::Shows(SAct::Play(eps.clone(), i)));
            r["a"] = bar(&[&if e.when > 0 { shows::day(e.when, year) } else { String::new() }, &left]).into();
            if !e.pic.is_empty() {
                r["art"] = pic(&e.pic).into();
            }
            if pos > 0. && total > 0. {
                r["p"] = (pos / total).min(1.).into();
            }
            r
        }).collect();
        json!({ "k": "songs", "rows": rows })
    }

    pub(super) fn talks_phone(&mut self, v: &View) -> Value {
        let Some(kind) = Kind::of(v) else { return json!({ "t": "", "blocks": [] }) };
        let (head, blocks) = match self.shows.open.clone() {
            Some(c) => self.show_blocks(kind, &c),
            None => self.list_blocks(kind),
        };
        let mut hero = json!({ "k": "hero", "t": head.name, "s": head.sub, "over": if self.shows.open.is_some() { head.kind } else { "" }, "icon": icon(head.sleeve.icon) });
        if !head.sleeve.art.is_empty() {
            hero["art"] = pic(&head.sleeve.art).into();
        }
        let btns: Vec<Value> = head.btns.into_iter().enumerate().map(|(i, (_, words, act))| json!({ "t": words, "do": self.tap(Act::Shows(act)), "main": i == 0 })).collect();
        if !btns.is_empty() {
            hero["btns"] = btns.into();
        }
        let mut b = vec![hero];
        for blk in blocks {
            match blk {
                Block::Find(hint) => b.push(json!({ "k": "input", "id": "showfind", "v": self.shows.q, "hint": hint, "do": "showfind:", "live": true, "icon": "FIND" })),
                Block::Section(t) => b.push(title(&t)),
                Block::Words(t, _) if t.ends_with('…') => b.push(json!({ "k": "busy", "t": t.trim_end_matches('…') })),
                Block::Words(t, _) => b.push(text(&t, "note")),
                Block::Fail(e, _) => {
                    let mut x = empty("X", &shows::fail_words(&e), "");
                    (x["x"], x["do"]) = ("Try again".into(), self.tap(Act::Shows(SAct::Again)).into());
                    b.push(x);
                }
                Block::Strip(_, cards) => {
                    if !cards.is_empty() {
                        let items: Vec<Value> = cards.into_iter().map(|c| self.show_card(c)).collect();
                        b.push(json!({ "k": "cards", "items": items }));
                    }
                }
                Block::About(a) => b.push(text(&a, "body")),
                Block::Credit(t) => b.push(text(&t, "note")),
                Block::Rows(eps, _) => b.push(self.ep_rows(&eps)),
            }
        }
        let key = match &self.shows.open {
            Some(c) => format!("{v:?}:{}", c["id"].as_str().or(c["feed"].as_str()).unwrap_or(&head.name)),
            None => format!("{v:?}"),
        };
        json!({ "key": key, "t": head.name, "kind": "list", "blocks": b })
    }

    pub(super) fn talks_do(&mut self, ctx: &egui::Context, word: &str) -> bool {
        let Some(q) = word.strip_prefix("showfind:") else { return false };
        self.act(ctx, Act::Shows(SAct::Find(q.strip_prefix('=').unwrap_or(q).to_string())));
        true
    }

    // a show open: Back closes it (to the list, or — opened from Search or the player — where the page before is)
    pub(super) fn talks_back(&mut self, v: &View) -> bool {
        self.shows.open.is_some() && self.shows_back(v.clone()).as_ref() == Some(v)
    }
}
