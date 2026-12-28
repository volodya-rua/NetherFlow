// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
//! Your stats (stats.rs).
use super::*;
use crate::stats::{fmt_mins, minutes, unit, Act as StAct};

const PERIODS: [(&str, &str); 3] = [("month", "This month"), ("year", "This year"), ("all", "All time")];

impl App {
    pub(super) fn stats_phone(&mut self) -> Value {
        let period = self.stats_period();
        let s = self.stats_for(period);
        let name = PERIODS.iter().find(|x| x.0 == period).map_or("This month", |x| x.1);
        let streak = if s.streak > 1 { format!("a {}-day streak", s.streak) } else { String::new() };
        let sub = bar(&[&minutes(s.secs), &crate::ui::many(s.days, "day"), &streak]);
        let card = self.tap(Act::Stats(StAct::Card));
        let mut pills: Vec<Value> = PERIODS.iter().map(|&(k, n)| json!({ "t": n, "main": k == period, "do": self.tap(Act::Stats(StAct::Period(k))) })).collect();
        pills.push(link("Save card", card));
        let mut b = vec![json!({ "k": "hero", "t": name, "s": sub, "over": "Your stats", "icon": "CHART", "small": true, "btns": pills })];
        if s.secs <= 0. {
            b.push(empty("CHART", "Nothing yet for this one.", "Play something: it counts as you listen."));
            return json!({ "t": "Your stats", "kind": "list", "blocks": b });
        }
        let plays = s.songs.iter().fold(0., |a, x| a + x.2);
        let nums = [(fmt_mins(s.secs), "minutes"), (plays.to_string(), "plays"), (s.artists.len().to_string(), "artists"), (s.streak.to_string(), "day streak")];
        b.push(json!({ "k": "stats", "items": nums.iter().map(|(v, t)| json!({ "v": v, "t": unit(v, t) })).collect::<Vec<_>>() }));
        b.push(title("Top songs"));
        let rows: Vec<Value> = s.songs.iter().take(10).enumerate().map(|(i, (t, secs, _))| {
            let mut r = self.row(t);
            (r["do"], r["menu"]) = (format!("statplay:{i}").into(), self.options(t, None).into());
            r["a"] = bar(&[&t.artist, &format!("{} min", fmt_mins(*secs))]).into();
            r
        }).collect();
        b.push(json!({ "k": "songs", "rows": rows }));
        for (head, l, most) in [("Top artists", &s.artists, 8), ("Top genres", &s.genres, 6)] {
            let Some(max) = l.first().map(|x| x.1) else { continue };
            b.push(title(head));
            let items: Vec<Value> = l.iter().take(most).map(|(n, v)| json!({ "t": n, "v": v / max, "x": format!("{} min", fmt_mins(*v)) })).collect();
            b.push(json!({ "k": "bars", "items": items }));
        }
        b.push(title("When you listen"));
        let hmax = s.hours.iter().copied().fold(1., f64::max);
        let items: Vec<Value> = s.hours.iter().enumerate().map(|(i, v)| json!({ "t": format!("{i:02}"), "v": v / hmax, "x": format!("{} min", fmt_mins(*v)) })).collect();
        b.push(json!({ "k": "bars", "items": items }));
        json!({ "t": "Your stats", "kind": "list", "blocks": b })
    }
}

impl App {
    // a top song played (the top ten after it): the computer's press closes the page, the phone's stays on it
    pub(super) fn stats_do(&mut self, ctx: &egui::Context, word: &str) -> bool {
        let Some(i) = word.strip_prefix("statplay:").and_then(|i| i.parse().ok()) else { return false };
        self.act(ctx, Act::Stats(StAct::Play(i)));
        self.page = Some(View::Stats);
        true
    }
}
