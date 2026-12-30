// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
//! About (about.rs): what the app is, the terms, privacy, licences and credits, each section a page with its own Back.
use super::*;
use crate::about::{self, html::Block as Blk, Act as AAct};

impl App {
    // a legal block's words and the links in them
    fn about_words(&mut self, b: &Blk, out: &mut Vec<Value>) {
        let links: Vec<(String, String)> = b.runs.iter().filter(|r| !r.href.is_empty() && !r.s.trim().is_empty()).map(|r| (r.s.trim().to_string(), r.href.clone())).collect();
        let all = b.text();
        let all = all.trim();
        let rows = |a: &mut App, links: &[(String, String)]| -> Value {
            let items: Vec<Value> = links.iter().map(|(t, h)| json!({ "t": t, "do": a.tap(Act::About(AAct::Link(h.clone()))), "go": true })).collect();
            json!({ "k": "rows", "items": items })
        };
        let only_links = links.len() == 1 && links[0].0 == all;
        if b.tag == "tr" {
            let cells: Vec<String> = b.cells.iter().map(|c| c.1.iter().map(|r| r.s.as_str()).collect::<String>().trim().to_string()).filter(|c| !c.is_empty()).collect();
            let head = b.cells.iter().all(|c| c.0);
            out.push(if head { text(&cells.join(" | "), "kick") } else { json!({ "k": "rows", "items": [{ "t": cells.first().cloned().unwrap_or_default(), "s": cells[1.min(cells.len())..].join(" | ") }] }) });
            return;
        }
        if all.is_empty() {
            return;
        }
        if !only_links {
            out.push(text(&if b.tag == "li" { format!("- {all}") } else { all.to_string() }, "body"));
        }
        if !links.is_empty() {
            out.push(rows(self, &links));
        }
    }

    /// "Before you press play": over everything at the first start, till it's agreed to — nothing streams before (about.rs).
    pub(in crate::phone) fn agree_sheet(&mut self) -> Option<Value> {
        let ticked = self.about_asks()?;
        let _k = crate::q::AsIs::new();
        let (all, counted) = (&about::docs().consent, self.about_counted());
        let say = |tag: &str| all.iter().find(|b| b.tag == tag).map_or(String::new(), |b| b.text().trim().to_string());
        let mut b: Vec<Value> = all
            .iter()
            .filter(|b| b.tag == "p" && !b.hidden)
            .map(|b| text(b.runs.iter().map(|r| if r.id == "countSay" && counted { about::COUNTED_SAY } else { &r.s }).collect::<String>().trim(), "body"))
            .collect();
        if let Some(s) = self.terms_news() {
            b.insert(0, text(&s, "body"));
        }
        let act = |a: &mut App, x: AAct| a.tap(Act::About(x));
        b.push(btns(vec![link("Terms of Use", act(self, AAct::Open("terms".into()))), link("Privacy Policy", act(self, AAct::Open("privacy".into())))]));
        if !counted {
            b.push(json!({ "k": "rows", "items": [{ "t": say("label"), "on": ticked, "do": act(self, AAct::Tick) }] }));
        }
        b.push(btns(vec![json!({ "t": "Agree & continue", "main": true, "do": act(self, AAct::Agree) }), link("Decline", act(self, AAct::Decline))]));
        Some(json!({ "key": "agree", "t": say("h2"), "s": say("div"), "must": true, "blocks": b }))
    }

    /// … and after it, once: the maker's Instagram (about.rs: insta_over). A TV has no browser of its own: its address alone.
    pub(in crate::phone) fn insta_sheet(&mut self) -> Option<Value> {
        if !self.insta_due() {
            return None;
        }
        let act = |a: &mut App, open| a.tap(Act::About(AAct::Insta(open)));
        let mut b = vec![json!({ "k": "me", "t": about::INSTA_NAME, "art": "\npfp:" }), text(about::INSTA_SAY, "body")];
        if crate::phone::tv() {
            b.push(text(&format!("instagram.com/{}", about::INSTA_NAME), "body"));
            b.push(btns(vec![json!({ "t": "Continue", "main": true, "do": act(self, false) })]));
        } else {
            b.push(btns(vec![json!({ "t": "Open Instagram", "main": true, "do": act(self, true) }), link("Continue", act(self, false))]));
        }
        Some(json!({ "key": "insta", "t": "Instagram", "s": "For further updates", "blocks": b }))
    }

    /// … and then, once after an update: what it brought (about/news.rs).
    pub(in crate::phone) fn news_sheet(&mut self) -> Option<Value> {
        if !self.news_due() {
            return None;
        }
        let (s, mut b) = self.news_blocks();
        b.push(btns(vec![json!({ "t": "Continue", "main": true, "do": self.tap(Act::About(AAct::News(false))) })]));
        Some(json!({ "key": "news", "t": "What's new", "s": s, "blocks": b }))
    }

    pub(super) fn about_phone(&mut self) -> Value {
        let _k = crate::q::AsIs::new();
        let (tab, text_i) = (self.about.tab.clone(), self.about.text);
        let docs = about::docs();
        let mut b = Vec::new();
        let name = self.app_name().to_string();
        let (t, key) = if let Some(i) = text_i.filter(|i| *i < about::licenses::TEXTS.len()) {
            let (file, body) = about::licenses::TEXTS[i];
            b.extend(body.split("\n\n").map(|p| text(p.trim(), "body")).filter(|t| t["t"] != ""));
            (file.trim_end_matches(".txt").to_string(), format!("about:{file}"))
        } else if tab == "credits" {
            let from = docs.about.iter().position(|b| b.tag == "h2").unwrap_or(docs.about.len());
            for blk in &docs.about[from..] {
                let tag: String = blk.runs.iter().filter(|r| blk.tag == "li" && r.tag == "small").map(|r| r.s.as_str()).collect();
                let s: String = if tag.is_empty() { blk.text() } else { blk.runs.iter().filter(|r| r.tag != "small").map(|r| r.s.as_str()).collect::<String>() };
                let s = s.trim();
                match (blk.tag.as_str(), blk.class.as_str()) {
                    ("h2", _) => {}
                    ("p", "lbl") => b.push(title(s)),
                    ("p", "cr-note") => b.push(text(s, "note")),
                    ("li", _) => b.push(json!({ "k": "rows", "items": [{ "t": s, "s": tag.trim() }] })),
                    _ => b.push(text(s, "big")),
                }
            }
            ("Credits".to_string(), "about:credits".to_string())
        } else if ["terms", "privacy", "licenses"].contains(&tab.as_str()) {
            let legal = &docs.legal;
            let from = legal.iter().position(|x| x.tag == "h2" && x.id == tab).unwrap_or(0);
            let to = legal[from + 1..].iter().position(|x| x.tag == "h2").map_or(legal.len(), |i| from + 1 + i);
            for blk in &legal[from + 1..to] {
                match blk.tag.as_str() {
                    "h3" => b.push(title(blk.text().trim())),
                    _ => self.about_words(blk, &mut b),
                }
            }
            (legal[from].text().trim().to_string(), format!("about:{tab}"))
        } else {
            let words = [("terms", "Terms of Use", "What you agree to by using it"), ("privacy", "Privacy", "What stays on your device"), ("licenses", "Licenses", "Open-source software, typefaces, data sources"), ("credits", "Credits", "Who made it, who tested it")];
            let items: Vec<Value> = words.iter().map(|(id, t, s)| json!({ "t": t, "s": s, "do": self.tap(Act::About(AAct::Open(id.to_string()))), "go": true })).collect();
            b.push(json!({ "k": "hero", "t": name, "s": "by Volodya.rua", "over": "About", "icon": "NOTE" }));
            b.push(json!({ "k": "rows", "items": items }));
            (name.clone(), "about".to_string())
        };
        json!({ "key": key, "t": t, "kind": "list", "blocks": b })
    }

    // a section open: Back closes it to the list of them (a licence's text: to the licences)
    pub(super) fn about_back(&mut self) -> bool {
        if self.about.text.take().is_some() {
            return true;
        }
        !std::mem::take(&mut self.about.tab).is_empty()
    }
}
