// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
//! What's under the sung line (Customize › Lyrics › Translation line and Backing vocals): its translation, its backing
//! vocals. Only AMLL's word-timed lyrics carry them (fetch::ttml_to_yrc). Classic draws both, the backing vocals lit on
//! their own times; the kit's looks that lay out the lines around the sung one (anim::beside) the translation; the looks
//! that lay themselves out neither, for now. lyrics.rs says each frame what's shown (set).
use super::{baseline, beside, bez, caps, come, ease, faded, lk, word, Stage};
use crate::lyrics::timing::Word;
use crate::lyrics::Lyr;
use crate::ui::{fade, txt, Fam, Th, Txt};
use eframe::egui::pos2;
use std::cell::RefCell;
use std::sync::Arc;

#[derive(Default)]
struct Now {
    tr: bool,
    bg: bool,
    l: Option<Arc<Lyr>>,
    i: Option<usize>,
}

thread_local! {
    static NOW: RefCell<Now> = RefCell::new(Now::default());
}

/// This frame's, before the stage is drawn: whether the translation and the backing vocals are shown, the song's lyrics
/// and the line being sung.
pub fn set(tr: bool, bg: bool, l: Option<&Arc<Lyr>>, i: Option<usize>) {
    NOW.with(|n| *n.borrow_mut() = Now { tr, bg, l: l.filter(|_| tr || bg).cloned(), i });
}

/// Line i's translation and backing vocals as they're shown now (empty: not shown, or it has none).
pub fn of(i: usize) -> (String, Vec<Word>) {
    NOW.with(|n| {
        let n = n.borrow();
        let Some(x) = n.l.as_ref().and_then(|l| l.lines.get(i)) else { return Default::default() };
        (if n.tr { x.tr.clone() } else { String::new() }, if n.bg { x.bg.clone() } else { Vec::new() })
    })
}

/// A translation's words: the lyrics pair's second face, as small as the line after and a little brighter, as written.
pub fn face(tr: &str, size: f32, th: Th) -> Txt<'_> {
    txt(tr, size, Fam::Lyr(1), th.ink(0.55))
}

/// The kit's (anim::beside_at): line i's translation, its middle where the line after's was (`next_y`, that line `sn`
/// big), and where that one goes now — under it; as it was while there's none.
pub fn kit(i: usize, next_y: f32, sn: f32) -> (String, f32, f32) {
    let tr = of(i).0;
    let down = if tr.is_empty() { 0. } else { 1.5 * sn };
    (tr, next_y, next_y + down)
}

/// … the room that translation takes in the kit's deck (none while there's none), as Classic's rows() counts it: the deck
/// taller by it, so it's centred whole (the line after kept off the seek bar at the biggest sizes).
pub fn kit_room(i: usize, sn: f32) -> f32 {
    if of(i).0.is_empty() { 0. } else { 1.5 * sn }
}

/// Classic's: what's under the line being sung, laid out — its backing vocals (a row of small words in its face, as
/// shown: romanized with it) and its translation —, and the room they take (h).
pub struct Rows {
    bg: Vec<String>,
    times: Vec<(f64, f64)>,
    tr: String,
    bs: f32, // (the backing vocals' size)
    bh: f32, // (their row's height)
    pub h: f32,
}

/// … for a sung line `px` big, the line after `sn` (none: a phone sideways, the sung line alone — nothing under it
/// either), in `w`: the backing vocals under half the line's size, smaller still where they'd be wider than the room.
pub fn rows(s: &Stage, px: f32, sn: f32, w: f32) -> Rows {
    let (tr, bg) = NOW.with(|n| n.borrow().i).map_or_else(Default::default, of);
    let all = bg.iter().map(|x| x.w.as_str()).collect::<Vec<_>>().join(" ");
    let mut r = Rows { bg: bg.iter().map(|x| crate::roman::shown_word(&all, &x.w).into_owned()).collect(), times: bg.iter().map(|x| (x.t, x.e)).collect(), tr, bs: 0., bh: 0., h: 0. };
    if sn <= 0. {
        return Rows { bg: Vec::new(), tr: String::new(), ..r };
    }
    if !r.bg.is_empty() {
        let w100 = r.bg.iter().map(|x| bg_face(s, x, 100.).width(&s.p)).sum::<f32>() + gap(s) * 100. * (r.bg.len() - 1) as f32;
        r.bs = (0.45 * px).min(100. * w / (w100 * 1.06).max(1.));
        r.bh = crate::fonts::cur_lh(&all) * r.bs;
    }
    r.h = s.near * (r.bh + if r.tr.is_empty() { 0. } else { 1.5 * sn });
    r
}

// the backing vocals' words: the sung line's face (Classic's, in capitals as Customize › Lyrics says), smaller
fn bg_face<'a>(s: &Stage, w: &'a str, px: f32) -> Txt<'a> {
    caps(txt(w, px, Fam::Lyr(0), s.th.ink).ls(0.012).up())
}

// the room between two of their words, in ems: Classic's (the face's space, its spacing and the page's .04em more)
fn gap(s: &Stage) -> f32 {
    let poster = |x: &str| txt(x, 100., Fam::Lyr(0), s.th.ink).ls(0.012).width(&s.p);
    (poster("A A") - poster("AA")) / 100. + 0.04 + crate::fonts::now().ws
}

/// … drawn from `y` down (under the sung line's rows), `w` wide and aligned as the lyrics are, each coming in with the
/// line: the backing vocals as its words do, lit as each is sung (no lift, no glow: quieter than the line); the
/// translation as the line after does, `sn` big.
pub fn draw(s: &Stage, r: &Rows, y: f32, sn: f32, w: f32) {
    let (p, th) = (&s.p, s.th);
    if !r.bg.is_empty() {
        let gs: Vec<_> = r.bg.iter().map(|x| bg_face(s, x, r.bs).galley(p)).collect();
        let gp = gap(s) * r.bs;
        let rw = gs.iter().map(|g| g.size().x).sum::<f32>() + gp * (gs.len() - 1) as f32;
        let probe = bg_face(s, "A", r.bs).galley(p);
        let base = (r.bh - probe.size().y) * 0.5 + baseline(&probe);
        let rtl = crate::fonts::rtl(&r.bg.concat());
        let (lit, dim) = (th.ink, fade(th.ink, 0.2));
        let colors = (lit, come(crate::fonts::to_come(lit, dim, 0.3))); // (the words to come as Customize › Lyrics has them)
        let e = bez(0.2, 0.9, 0.3, 1., s.since / 0.4);
        let mut x = s.room.left() + (w - rw) * s.al;
        for k in 0..gs.len() {
            let i = if rtl { gs.len() - 1 - k } else { k }; // (right to left: the last word leftmost)
            let (t0, t1) = r.times[i];
            let prog = ((s.t - t0) / (t1 - t0).max(0.05)).clamp(0., 1.) as f32;
            let at = pos2(x, y + base - baseline(&gs[i]) + (1. - e) * 0.306 * r.bs * lk().rise);
            word(&faded(p, e * s.near), &gs[i], None, at, r.bs, prog, 0., colors, th.a);
            x += gs[i].size().x + gp;
        }
    }
    if !r.tr.is_empty() {
        let e = ease((s.since - 0.1) / 0.5);
        beside(s, &faded(p, e), face(&r.tr, sn, th), y + r.bh + 0.75 * sn + (1. - e) * 0.33 * sn, w, s.al);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // shown only as picked, line by line; the kit's line after moves down only under a translation
    #[test]
    fn shown_as_picked() {
        let raw = "[1000,2000](1000,500,0)Hola (1500,500,0)amigo\n[3000,1000](3000,500,0)Adios\n[t1000,2000]Hello friend\n[b1000,2000](2500,400,0)(oh (2900,300,0)oh)";
        let l = Arc::new(Lyr::new(raw, true, "", "word-synced lyrics", "", "", true, &[]));
        let bare = |(t, b): (String, Vec<Word>)| (t, b.into_iter().map(|w| w.w).collect::<Vec<_>>());
        set(false, false, Some(&l), Some(0));
        assert_eq!(bare(of(0)), (String::new(), vec![]));
        set(true, false, Some(&l), Some(0));
        assert_eq!(bare(of(0)), ("Hello friend".to_string(), vec![]));
        set(true, true, Some(&l), Some(0));
        assert_eq!(bare(of(0)), ("Hello friend".to_string(), vec!["(oh".to_string(), "oh)".to_string()]));
        assert_eq!(bare(of(1)), (String::new(), vec![]));
        assert_eq!(bare(of(9)), (String::new(), vec![]));
        assert_eq!(kit(0, 100., 20.), ("Hello friend".to_string(), 100., 130.));
        assert_eq!(kit(1, 100., 20.), (String::new(), 100., 100.));
        assert_eq!((kit_room(0, 20.), kit_room(1, 20.)), (30., 0.));
        set(false, false, None, None);
        assert_eq!(kit(0, 100., 20.), (String::new(), 100., 100.));
    }
}
