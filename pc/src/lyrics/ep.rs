// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// The stage while talk plays — a podcast's episode, an audiobook's chapter, a concert's song (the page's epStage, its
// .deck.ep-stage): what it is and whose, its name large, what it's about. No lyrics are looked for (the page's
// playEpisode), no song map. Nothing in it moves of its own: it leans to the mouse as the lyrics' deck does (lyrics.rs
// draws it inside that lean).
use super::stage::Stage;
use crate::model::Track;
use crate::ui::{lbl, txt, Fam, Txt};
use eframe::egui::{pos2, Align2, Galley, Painter, Stroke};
use std::sync::Arc;

// (the page's body's letter-spacing, .03em of its 11 px: inherited as that length)
const LS: f32 = 0.33;

/// Its words, as the page has them: what it is and whose — a podcast's show, a book's title, a concert's band —, and what
/// it's about: an episode's own words, a concert's where and when with the Archive's credit ("": nothing).
pub fn words(t: &Track) -> (String, String) {
    if t.id.starts_with("bk:") {
        (format!("Audiobook | {}", t.album), t.about.clone())
    } else if t.id.starts_with("lv:") {
        (format!("Live | {}", t.artist), format!("{} | from {}", t.album, crate::shows::LMA))
    } else if t.id.starts_with("rd:") {
        (format!("Live radio | {}", t.artist), format!("{} | from {}", t.about, crate::stations::CREDIT).trim_start_matches(" | ").to_string())
    } else {
        (format!("Podcast | {}", t.artist), t.about.clone())
    }
}

/// The deck, from the stage's left, in its middle top to bottom: the count (.count.lbl: a short line and its words in
/// the accent); 2.4vh and 14 px under it, its name (.ep-title: the lyrics pair's big face in capitals, clamp(30px,
/// min(5.4vw, 9vh), 78px) on lines 1.02 of it, four at most); 14 px under that, what it's about (.ep-about: the pair's
/// italic, clamp(15px, 1.5vw, 20px) on lines 1.45 of it, 62ch wide at most, four lines, the ink at 70 %).
pub fn draw(s: &Stage, t: &Track) {
    let (p, th, vw, vh) = (&s.p, s.th, s.win.x, s.win.y);
    let (head, about) = words(t);
    let (x, w) = (s.room.left(), s.room.width().min(1500.));
    let ts = (0.054 * vw).min(0.09 * vh).clamp(30., 78.);
    // (a phone sideways, its controls under it or not: as many rows as there's room for)
    let rows = |used: f32, lh: f32| if s.near < 1. || crate::phone::on() && !crate::phone::tv() && vw > vh { ((s.room.height() - used - 0.024 * vh) / lh).floor().clamp(0., 4.) as usize } else { 4 };
    let title = clamp(p, txt(&t.title, ts, Fam::Lyr(0), th.ink).ls(LS / ts).up().lh(1.02 * ts).wrap(w), rows(30.8, 1.02 * ts).max(1));
    let fs = (0.015 * vw).clamp(15., 20.);
    let aw = (txt("0", fs, Fam::Lyr(2), th.ink).width(p) * 62.).min(w);
    let n = rows(44.8 + title.size().y, 1.45 * fs);
    let about = (!about.is_empty() && n > 0).then(|| clamp(p, txt(&about, fs, Fam::Lyr(2), th.ink(0.7)).ls(LS / fs).lh(1.45 * fs).wrap(aw), n));
    let y = s.room.center().y - (16.8 + 0.024 * vh + 14. + title.size().y + about.as_ref().map_or(0., |g| 14. + g.size().y)) * 0.5;
    p.hline(x..=x + 34., y + 8.4, Stroke::new(1., th.a));
    lbl(&head, th.a).max(w - 46.).paint(p, pos2(x + 46., y + 8.4), Align2::LEFT_CENTER);
    let y = y + 16.8 + 0.024 * vh + 14.;
    let under = y + title.size().y + 14.;
    p.galley(pos2(x, y), title, th.ink);
    if let Some(g) = about {
        p.galley(pos2(x, under), g, th.ink(0.7));
    }
}

// the page's -webkit-line-clamp: on `n` rows at most, the last ended in "…" — as much of the words as fits so
fn clamp(p: &Painter, t: Txt, n: usize) -> Arc<Galley> {
    let g = t.galley(p);
    if g.rows.len() <= n {
        return g;
    }
    let at: Vec<usize> = t.s.char_indices().map(|(i, _)| i).collect();
    let cut = |k: usize| format!("{}…", t.s[..at[k]].trim_end());
    let (mut lo, mut hi) = (0, at.len()); // (the first lo letters fit, hi don't)
    while hi - lo > 1 {
        let m = (lo + hi) / 2;
        if (Txt { s: &cut(m), ..t.clone() }).galley(p).rows.len() <= n {
            lo = m;
        } else {
            hi = m;
        }
    }
    let s = cut(lo);
    Txt { s: &s, ..t }.galley(p)
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{self, Color32};

    // the page's words for each kind; four rows at most, the last ended in "…", and a short one as it is
    #[test]
    fn the_stage_while_talk_plays() {
        let ep = Track { id: "ep:1".into(), title: "Episode 12: Endings".into(), artist: "Made-up show".into(), album: "Nobody & Co".into(), about: "What happens.".into(), ep: "https://x/12.mp3".into(), ..Default::default() };
        assert_eq!(words(&ep), ("Podcast | Made-up show".into(), "What happens.".into()));
        let book = Track { id: "bk:1".into(), artist: "Anne Author".into(), album: "The Made-up Voyage".into(), ..ep.clone() };
        assert_eq!(words(&book).0, "Audiobook | The Made-up Voyage");
        let live = Track { id: "lv:1".into(), artist: "The Stand-ins".into(), album: "Pretend Hall | Nowhere, NY | 2001-06-15".into(), about: String::new(), ..ep };
        assert_eq!(words(&live), ("Live | The Stand-ins".into(), "Pretend Hall | Nowhere, NY | 2001-06-15 | from the Internet Archive Live Music Archive".into()));
        let ctx = egui::Context::default();
        let _ = ctx.run_pass(egui::RawInput::default(), |ctx| {
            let p = ctx.layer_painter(egui::LayerId::background());
            let long = "What happens in this episode, and why it matters to anyone who listens all the way to its end. ".repeat(4);
            let g = clamp(&p, txt(&long, 15., Fam::Mono, Color32::WHITE).wrap(300.), 4);
            let last: String = g.rows.last().unwrap().glyphs.iter().map(|x| x.chr).collect();
            assert!(g.rows.len() == 4 && last.ends_with('…'), "{} rows, the last {last:?}", g.rows.len());
            let more = clamp(&p, txt(&long, 15., Fam::Mono, Color32::WHITE).wrap(300.), 5);
            assert!(more.rows.len() == 5, "five rows asked for");
            let short = clamp(&p, txt("What happens.", 15., Fam::Mono, Color32::WHITE).wrap(300.), 4);
            assert_eq!(short.text(), "What happens.");
        });
    }
}
