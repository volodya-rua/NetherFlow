// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// "Your story", the maker (the page's #story dialog, grown): the story as it'll be on one side — made again off the
// screen's thread a moment after an option changes — and its options on the other in sections (under it, on a narrow
// window): Clip, Lyrics, What's shown, Background, Format. Under both, the clip's range on the song's timeline, its two
// handles dropped by the lyric lines' starts; then the line that says what's happening, Close, Copy, Save picture and
// Save video.
use super::{pic_px, shown_at, snap, Act, Drag, OPTS};
use crate::pages::{link, shadow};
use crate::screen::Cx;
use crate::themes::look::{self, B};
use crate::ui::{self, fade, lbl, mmss, txt, Fam, Th};
use crate::App;
use eframe::egui::{self, pos2, vec2, Align2, Color32, Painter, Pos2, Rect, Sense, Stroke, StrokeKind};

/// The options' list as it's drawn: where it is, scrolled how far, the presses it gives.
struct Form<'a> {
    ui: &'a mut egui::Ui,
    p: Painter,
    th: Th,
    clip: Rect,
    x: f32,
    w: f32,
    y: f32, // (down the list, from its top: scrolled by `off`)
    off: f32,
    acts: Vec<Act>,
}

impl Form<'_> {
    fn at(&self, y: f32) -> f32 {
        self.clip.top() + y - self.off
    }
    // (pressed where it's seen: none where it's scrolled out of the list)
    fn hit(&mut self, id: &str, r: Rect, name: &str) -> Option<egui::Response> {
        let seen = r.intersect(self.clip);
        (seen.width() > 0. && seen.height() > 0.).then(|| ui::hit(self.ui, id, seen, name))
    }
    // A section's name: the italic face, a hairline under it
    fn section(&mut self, name: &str) {
        self.y += if self.y > 0. { 22. } else { 4. };
        let y = self.at(self.y);
        txt(name, 21., Fam::SerifI, self.th.ink).paint(&self.p, pos2(self.x, y + 12.), Align2::LEFT_CENTER);
        self.p.hline(self.x..=self.x + self.w, y + 30., Stroke::new(1., self.th.hair()));
        self.y += 42.;
    }
    // (an option's name over what it is)
    fn label(&mut self, name: &str, live: bool) {
        lbl(name, self.th.ink(if live { 0.6 } else { 0.3 })).paint(&self.p, pos2(self.x, self.at(self.y) + 7.), Align2::LEFT_CENTER);
        self.y += 20.;
    }
    // A row of choices, as Settings' are (the page's .seg buttons, a theme's own): the one picked in the mood's colour;
    // onto as many rows as they take. `face`: each in its own pair's faces (Font).
    fn choice(&mut self, label: &str, name: &str, choices: &[&str], cur: &str, live: bool, face: bool) {
        self.label(label, live);
        let ctx = self.ui.ctx().clone();
        let th = self.th;
        let width = |p: &Painter, c: &str| {
            let own = if face { crate::fonts::chip_w(p, c) } else { None };
            own.unwrap_or_else(|| txt(c, 10., Fam::Mono, th.ink).ls(0.1).up().css_width(p) + 28.) + look::wider(B::Seg).iter().sum::<f32>()
        };
        let mut x = self.x;
        for c in choices {
            let cw = width(&self.p, c);
            if x > self.x && x + cw > self.x + self.w {
                (x, self.y) = (self.x, self.y + 38.);
            }
            let b = Rect::from_min_size(pos2(x, self.at(self.y)), vec2(cw, 30.));
            x += cw + 6.;
            let sel = *c == cur;
            let Some(hr) = self.hit(&format!("story-{name}-{c}"), b, &format!("{label}: {c}")) else { continue };
            let over = ctx.animate_bool_with_time(egui::Id::unique(("story-h", name, *c)), live && hr.hovered(), crate::cursor::secs(0.2));
            let lk = look::button(&self.p, &th, b, B::Seg, sel, over, live);
            let k = crate::screen::css(&ctx, egui::Id::unique(("story-sel", name, *c)), sel, 0.2, crate::island::EASE);
            if lk.is_none() {
                self.p.rect_filled(b, crate::themes::look::ends(b), fade(th.a, 0.12 * k + 0.05 * over));
                self.p.rect_stroke(b, crate::themes::look::ends(b), Stroke::new(1., ui::mix(if live { th.hair() } else { th.ink(0.07) }, th.a, k)), StrokeKind::Inside);
            }
            let col = lk.as_ref().map_or(ui::mix(if live { th.ink } else { th.ink(0.3) }, th.a, k), |l| l.ink);
            if !(face && crate::fonts::chip(&self.p, c, b, col)) {
                let t = txt(c, 10., Fam::Mono, col).ls(0.1).up();
                match &lk {
                    Some(l) => l.words(&self.p, t, b.center(), Align2::CENTER_CENTER),
                    None => t.paint(&self.p, b.center(), Align2::CENTER_CENTER),
                };
            }
            if hr.clicked() && live {
                self.acts.push(Act::Set(name.into(), c.to_string()));
            }
        }
        self.y += 30. + 16.;
    }
    // A slider, 0 to `max` (its value after it, with its unit): the mood's colour up to its knob — the track in by the
    // knob's size at each end, so the knob is whole at every value
    fn slider(&mut self, label: &str, name: &str, v: f32, max: f32, unit: &str) {
        self.label(label, true);
        let th = self.th;
        let (r, x0) = (9., self.x + 9.);
        let tw = self.w - 64. - 2. * r;
        let y = self.at(self.y) + 12.;
        let k = (v / max).clamp(0., 1.);
        let track = Rect::from_min_size(pos2(x0, y - 2.), vec2(tw, 4.));
        self.p.rect_filled(track, 2., th.hair());
        self.p.rect_filled(Rect::from_min_max(track.min, pos2(track.left() + tw * k, track.bottom())), 2., th.a);
        let knob = pos2(track.left() + tw * k, y);
        self.p.circle_filled(knob, 8., th.a);
        self.p.circle_stroke(knob, 8., Stroke::new(1.5, th.bg));
        look::dome(&self.p, knob, 8., 999.);
        txt(&format!("{}{unit}", v.round()), 11., Fam::Mono, th.ink(0.75)).paint(&self.p, pos2(self.x + self.w, y), Align2::RIGHT_CENTER);
        let hit = Rect::from_min_max(pos2(x0 - r, y - 14.), pos2(x0 + tw + r, y + 14.)).intersect(self.clip);
        if hit.height() > 0. {
            let r = self.ui.interact(hit, egui::Id::unique(("story-slider", name)), Sense::click_and_drag());
            if r.hovered() || r.dragged() {
                self.ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if let Some(at) = r.interact_pointer_pos().filter(|_| r.dragged() || r.clicked()) {
                let n = (((at.x - x0) / tw).clamp(0., 1.) * max).round();
                if n != v.round() {
                    self.acts.push(Act::Set(name.into(), format!("{n}")));
                }
            }
        }
        self.y += 24. + 16.;
    }
    // (a press as the page's .link: its words in capitals, a line under them)
    fn link(&mut self, id: &str, words: &str) -> bool {
        let at = pos2(self.x, self.at(self.y) + 12.);
        let seen = self.clip.contains(at);
        let col = self.th.a;
        self.y += 24. + 12.;
        seen && link(self.ui, &self.p, id, at, words, col).clicked()
    }
}

/// Where everything is in the dialog for a window w × h: itself, the picture's box, the options, the timeline, its foot.
struct Lay {
    r: Rect,
    pic: Rect,
    opts: Rect,
    line: Rect,
    foot: Rect,
}

fn lay(w: f32, h: f32) -> Lay {
    let (bw, bh) = ((w - 32.).min(1120.), (h - 32.).min(800.));
    let r = Rect::from_min_size(pos2((w - bw) / 2., (h - bh) / 2.), vec2(bw, bh));
    let inner = r.shrink(22.);
    let foot = Rect::from_min_max(pos2(inner.left(), inner.bottom() - 40.), inner.max);
    let line = Rect::from_min_max(pos2(inner.left(), foot.top() - 12. - 56.), pos2(inner.right(), foot.top() - 12.));
    let body = Rect::from_min_max(pos2(inner.left(), inner.top() + 34.), pos2(inner.right(), line.top() - 14.));
    let (pic, opts) = if bw >= 720. {
        let pw = (body.width() * 0.4).min(440.);
        (Rect::from_min_size(body.min, vec2(pw, body.height())), Rect::from_min_max(pos2(body.left() + pw + 28., body.top()), body.max))
    } else {
        let ph = (body.height() * 0.42).min(300.);
        (Rect::from_min_size(body.min, vec2(body.width(), ph)), Rect::from_min_max(pos2(body.left(), body.top() + ph + 14.), body.max))
    };
    Lay { r, pic, opts, line, foot }
}

impl App {
    /// "Your story" over every screen, once its picture's first made: the picture, its options, the clip's timeline, the
    /// line under them, Close, Copy, Save picture and Save video.
    pub fn story_over(&mut self, ui: &mut egui::Ui, c: &Cx, acts: &mut Vec<crate::Act>) {
        let (ctx, w, h) = (c.ctx.clone(), c.w, c.h);
        let l = lay(w, h);
        // (the picture made again once the options have stayed a moment, at the pixels it's shown at — made again from
        // the full one, as a browser shrinks a picture, when only the window's size changes them)
        let t = self.t;
        let ask = {
            let Some(s) = self.story.open.as_mut() else { return };
            if s.data.is_none() {
                return;
            }
            s.px = pic_px(s.opts.get("Format"), l.pic.width(), l.pic.height(), c.ppp);
            if let Some((pic, tex)) = s.pic.as_mut() {
                if tex.size() != s.px && pic.opts.get("Format") == s.opts.get("Format") {
                    *tex = ctx.load_texture("story", shown_at(&pic.full, s.px), egui::TextureOptions::LINEAR);
                }
            }
            let ask = s.asked.as_ref() != Some(&s.opts) && t - s.changed >= 0.12;
            if s.asked.as_ref() != Some(&s.opts) && !ask {
                ctx.request_repaint_after(std::time::Duration::from_millis(40));
            }
            ask
        };
        if ask {
            self.story_ask();
        }
        if !self.story.open.as_ref().is_some_and(|s| s.pic.is_some()) {
            return;
        }
        self.about_face(&c.ctx); // (the note's face, the system's: about.rs)
        let picker = crate::picker::is_open(); // (the colour picker over it has the keys)
        let ui = &mut self.kbd_modal(ui, "story");
        let mut out: Vec<Act> = Vec::new();
        if !picker && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            out.push(Act::Close);
        }
        // (the dim behind it at once; the dialog comes in as one layer: smooth.rs; nothing under it takes a press)
        c.p.rect_filled(c.s, 0., fade(c.th.bg, 0.82));
        ui.interact(c.s, egui::Id::unique("story-behind"), Sense::CLICK | Sense::DRAG);
        let p = c.p.clone();
        let own = look::panel(c, &p, l.r, self.still); // (a theme's own panel, and the colours on it: themes/look.rs)
        let th = own.unwrap_or(c.th);
        if own.is_none() && !look::frost(c, &p, l.r, 22., 1.) {
            shadow(&p, l.r, 22., 40., 120., 0.7);
            p.rect_filled(l.r, 22., th.bg);
            p.rect_stroke(l.r, 22., Stroke::new(1., th.hair()), StrokeKind::Inside);
        }
        ui.interact(l.r, egui::Id::unique("story-card"), Sense::CLICK);
        let s = self.story.open.as_mut().unwrap();
        let data = s.data.clone().unwrap();
        // its name: Your story | the song
        let kick = lbl("Your story", th.a);
        let kw = kick.css_width(&p);
        kick.paint(&p, pos2(l.r.left() + 22., l.r.top() + 30.), Align2::LEFT_CENTER);
        lbl(&format!("| {}", s.t.title), th.ink(0.55)).max(l.r.width() - 80. - kw).paint(&p, pos2(l.r.left() + 22. + kw + 8., l.r.top() + 30.), Align2::LEFT_CENTER);

        // the picture: each of its pixels one of the screen's; veiled a little while a newer one's being made
        let Some((pic, tex)) = &s.pic else { return };
        let size = vec2(tex.size()[0] as f32, tex.size()[1] as f32) / c.ppp;
        let ir = Rect::from_min_size(crate::icons::snap(l.pic.center() - size / 2., c.ppp), size);
        s.at = [ir.left(), ir.top(), ir.width(), ir.height()];
        shadow(&p, ir, 14., 20., 60., 0.5);
        p.add(egui::epaint::RectShape::filled(ir, 14., Color32::WHITE).with_texture(tex.id(), Rect::from_min_max(pos2(0., 0.), pos2(1., 1.))));
        let stale = crate::screen::css(&ctx, egui::Id::unique("story-stale"), pic.opts != s.opts, 0.3, crate::island::EASE);
        if stale > 0. {
            p.rect_filled(ir, 14., fade(th.bg, 0.3 * stale));
        }
        // (the video being made: how far, along the picture's foot)
        if let Some((_, pc)) = &s.video {
            let bar = Rect::from_min_size(pos2(ir.left() + 16., ir.bottom() - 18.), vec2(ir.width() - 32., 4.));
            p.rect_filled(bar, 2., fade(Color32::BLACK, 0.4));
            p.rect_filled(Rect::from_min_size(bar.min, vec2(bar.width() * *pc as f32 / 100., 4.)), 2., th.a);
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }

        // the options, in their list (the wheel scrolls it, under the pointer)
        let clip = l.opts;
        let mut wheel = if ctx.pointer_hover_pos().is_some_and(|at| clip.contains(at) && !picker) { ctx.input_mut(|i| std::mem::take(&mut i.smooth_scroll_delta.y)) } else { 0. };
        let o = s.opts.clone();
        let mut f = Form { ui, p: p.with_clip_rect(clip), th, clip, x: clip.left(), w: clip.width() - 14., y: 0., off: s.scroll, acts: Vec::new() };
        // Clip: from when to when, and the lines to start or end it at
        f.section("Clip");
        lbl(&format!("From {} | to {} | {:.0} s", mmss(o.from), mmss(o.to), o.to - o.from), th.ink(0.75)).paint(&f.p, pos2(f.x, f.at(f.y) + 7.), Align2::LEFT_CENTER);
        f.y += 24.;
        if data.timed && !data.ls.is_empty() {
            let rows = 6.;
            let box_r = Rect::from_min_size(pos2(f.x, f.at(f.y)), vec2(f.w, rows * 28.));
            let all = data.ls.len() as f32 * 28.;
            let shown = |i: usize| crate::roman::shown(&data.ls[i].text).into_owned();
            if s.lines_scroll.is_nan() {
                let first = data.ls.iter().position(|x| x.t - data.shift >= o.from - 0.5).unwrap_or(0);
                s.lines_scroll = (first as f32 * 28. - 28.).max(0.);
            }
            if ctx.pointer_hover_pos().is_some_and(|at| box_r.intersect(clip).contains(at)) {
                s.lines_scroll -= std::mem::take(&mut wheel); // (the wheel over the lines scrolls them, not the list)
            }
            s.lines_scroll = s.lines_scroll.clamp(0., (all - box_r.height()).max(0.));
            if !look::piece(&f.p, box_r, 12., Color32::TRANSPARENT, 0., 1.) {
                f.p.rect_stroke(box_r, 12., Stroke::new(1., th.hair()), StrokeKind::Inside);
            }
            let inner = box_r.shrink(1.).intersect(clip);
            let pl = p.with_clip_rect(inner);
            let fw = lbl("From", th.ink).css_width(&p);
            let tw = lbl("To", th.ink).css_width(&p);
            for (i, ln) in data.ls.iter().enumerate() {
                let y = box_r.top() + i as f32 * 28. - s.lines_scroll;
                if y + 28. < inner.top() || y > inner.bottom() {
                    continue;
                }
                let t0 = ln.t - data.shift;
                let inside = t0 + 0.5 >= o.from && t0 < o.to;
                if inside {
                    pl.rect_filled(Rect::from_min_size(pos2(box_r.left() + 1., y + 5.), vec2(2.5, 18.)), 2., th.a);
                }
                txt(&mmss(t0.max(0.)), 10., Fam::Mono, th.ink(0.45)).paint(&pl, pos2(box_r.left() + 14., y + 14.), Align2::LEFT_CENTER);
                let room = box_r.width() - 64. - fw - tw - 40.;
                txt(&shown(i), 13., Fam::Sans, th.ink(if inside { 1. } else { 0.6 })).max(room).paint(&pl, pos2(box_r.left() + 64., y + 14.), Align2::LEFT_CENTER);
                for (k, words, ww, x) in [(0, "From", fw, box_r.right() - 14. - tw - 18. - fw), (1, "To", tw, box_r.right() - 14. - tw)] {
                    let r = Rect::from_min_size(pos2(x - 4., y + 2.), vec2(ww + 8., 24.)).intersect(inner);
                    if r.height() <= 0. {
                        continue;
                    }
                    let hr = ui::hit(f.ui, &format!("story-line-{i}-{k}"), r, &format!("{words} this line"));
                    lbl(words, if hr.hovered() { th.a } else { th.ink(0.45) }).paint(&pl, pos2(x, y + 14.), Align2::LEFT_CENTER);
                    if hr.clicked() {
                        // (from: a moment before the line; to: as the next starts — or 4 s on, the last)
                        let to = data.ls.get(i + 1).map_or(t0 + 4., |n| n.t - data.shift);
                        f.acts.push(if k == 0 { Act::Clip(Some((t0 - 0.4).max(0.)), None) } else { Act::Clip(None, Some(to)) });
                    }
                }
            }
            f.y += rows * 28. + 10.;
        } else {
            txt("Lyrics not timed: set the clip on the timeline below.", 12., Fam::Sans, th.ink(0.55)).wrap(f.w).paint(&f.p, pos2(f.x, f.at(f.y)), Align2::LEFT_TOP);
            f.y += 28.;
        }
        // Lyrics
        f.section("Lyrics");
        let lyr = o.on("Lyrics");
        f.choice("Lyrics", "Lyrics", &["On", "Off"], o.get("Lyrics"), true, false);
        f.choice("Lines at once", "Lines", &["1", "2", "3", "4"], o.get("Lines"), lyr, false);
        f.choice("Style", "Style", &["Fade", "Word by word", "Karaoke", "Pop"], o.get("Style"), lyr, false);
        f.choice("Size", "Size", &["Small", "Medium", "Large", "Huge"], o.get("Size"), lyr, false);
        f.choice("Place", "Place", &["Top", "Middle", "Bottom"], o.get("Place"), lyr, false);
        f.choice("Alignment", "Alignment", &["Left", "Centre", "Right"], o.get("Alignment"), lyr, false);
        f.choice("Font", "Font", &super::fonts(), o.get("Font"), lyr, true);
        // What's shown
        f.section("What's shown");
        for (name, label) in [("Cover", "Cover"), ("Title and artist", "Title and artist"), ("Timeline", "Timeline"), ("Beat bars", "Beat bars")] {
            let cs = OPTS.iter().find(|x| x.0 == name).map_or(&[][..], |x| x.1);
            f.choice(label, name, cs, o.get(name), true, false);
        }
        // Background: the app's, a scene, the cover, the Gradient, a colour, your picture — dimmed, blurred
        f.section("Background");
        f.choice("Background", "Background", &super::backs(&data.mine), o.get("Background"), true, false);
        match o.get("Background") {
            "Colour" => {
                let sw = pos2(f.x + 12., f.at(f.y) + 12.);
                let col = crate::moods::hex_of(o.get("Colour")).map_or(Color32::BLACK, |x| Color32::from_rgb((x >> 16) as u8, (x >> 8) as u8, x as u8));
                f.p.circle_filled(sw, 11., col);
                f.p.circle_stroke(sw, 10.5, Stroke::new(1., Color32::from_white_alpha(46)));
                f.x += 34.;
                if f.link("story-colour", &format!("Pick a colour… | {}", o.get("Colour"))) {
                    f.acts.push(Act::PickColour);
                }
                f.x -= 34.;
            }
            b @ (super::OWN | "Pictures" | crate::extreme::mv::OWN) => {
                let name = std::path::Path::new(o.get("Picture")).file_name().map_or(String::new(), |n| n.to_string_lossy().into_owned());
                if b == super::OWN && f.link("story-file", if name.is_empty() { "Choose a picture or video…" } else { "Choose another picture or video…" }) {
                    f.acts.push(Act::PickFile);
                }
                f.choice("Fit", "Fit", &["Fill", "Fit"], o.get("Fit"), true, false);
                f.choice("Where it sits", "Position", &["Top", "Middle", "Bottom"], o.get("Position"), true, false);
            }
            _ => {}
        }
        // (that it moves in the video, or why it can't be shown: said by the picture made for it)
        if let Some((p, _)) = s.pic.as_ref().filter(|p| !p.0.back.is_empty() && ["Background", "Picture"].iter().all(|k| p.0.opts.get(k) == o.get(k))) {
            let t = txt(&p.back, 12., Fam::Sans, th.ink(0.55)).wrap(f.w);
            f.y += t.paint(&f.p, pos2(f.x, f.at(f.y) - 4.), Align2::LEFT_TOP).height() + 12.;
        }
        f.slider("Dim", "Dim", o.num("Dim"), 80., " %");
        f.slider("Blur", "Blur", o.num("Blur"), 100., "");
        // Format
        f.section("Format");
        f.choice("Shape", "Format", &["Story", "Square", "Wide"], o.get("Format"), true, false);
        f.choice("Video", "Video", &["720p", "1080p"], o.get("Video"), true, false);
        f.choice("Frames a second", "Frames", &["30", "60"], o.get("Frames"), true, false);
        let most = (f.y - clip.height() + 20.).max(0.);
        let (fy, mut fa) = (f.y, std::mem::take(&mut f.acts));
        drop(f);
        s.scroll = (s.scroll - wheel).clamp(0., most);
        // (a thin bar at the list's edge: how much of it is seen, and where)
        if most > 0. {
            let k = clip.height() / fy;
            let bar = Rect::from_min_size(pos2(clip.right() - 3., clip.top() + s.scroll * k), vec2(3., clip.height() * k));
            p.rect_filled(bar, 2., th.ink(0.18));
        }
        out.append(&mut fa);

        // the timeline: the song from its start to its end, its lines' starts marked, the clip's range on it with a handle
        // at each end (dragged: dropped by a line's start, if one's near) — or moved whole
        let tl = l.line;
        let len = data.len.max(1.);
        let track = Rect::from_min_max(pos2(tl.left() + 8., tl.center().y + 2.), pos2(tl.right() - 8., tl.center().y + 8.));
        let x_of = |t: f64| track.left() + (t / len) as f32 * track.width();
        let t_of = |x: f32| ((x - track.left()) / track.width()) as f64 * len;
        p.rect_filled(track, 3., th.ink(0.1));
        let marks: Vec<f64> = if data.timed { data.ls.iter().map(|x| (x.t - data.shift - 0.4).max(0.)).collect() } else { Vec::new() };
        for m in &marks {
            let x = x_of(*m + 0.4);
            p.vline(x, track.bottom() + 3.0..=track.bottom() + 8., Stroke::new(1., th.ink(0.25)));
        }
        let (x0, x1) = (x_of(o.from), x_of(o.to));
        let range = Rect::from_min_max(pos2(x0, track.top()), pos2(x1, track.bottom()));
        // (no glow round the range or its handles, as the sliders' balls have none — the user's word, 21 Dec)
        p.rect_filled(range, 3., fade(th.a, 0.7));
        for x in [x0, x1] {
            let hd = Rect::from_center_size(pos2(x, track.center().y), vec2(8., 26.));
            p.rect_filled(hd, 4., th.a);
            p.rect_stroke(hd, 4., Stroke::new(1., fade(th.bg, 0.6)), StrokeKind::Inside);
        }
        fn mono(s: &str, col: Color32) -> ui::Txt<'_> {
            txt(s, 10., Fam::Mono, col)
        }
        let ty = track.top() - 16.;
        mono(&mmss(o.from), th.ink(0.8)).paint(&p, pos2(x0 - 6., ty), Align2::RIGHT_CENTER);
        mono(&mmss(o.to), th.ink(0.8)).paint(&p, pos2(x1 + 6., ty), Align2::LEFT_CENTER);
        mono(&format!("{:.0} s", o.to - o.from), th.a).paint(&p, pos2((x0 + x1) / 2., track.bottom() + 18.), Align2::CENTER_CENTER);
        mono("00:00", th.ink(0.4)).paint(&p, pos2(track.left(), track.bottom() + 18.), Align2::LEFT_CENTER);
        mono(&mmss(len), th.ink(0.4)).paint(&p, pos2(track.right(), track.bottom() + 18.), Align2::RIGHT_CENTER);
        let r = ui.interact(tl, egui::Id::unique("story-timeline"), Sense::click_and_drag());
        let near = |x: f32, at: Pos2| (at.x - x).abs() <= 10.;
        if r.hovered() {
            ctx.set_cursor_icon(if r.hover_pos().is_some_and(|at| near(x0, at) || near(x1, at)) { egui::CursorIcon::ResizeHorizontal } else { egui::CursorIcon::PointingHand });
        }
        if let Some(at) = r.interact_pointer_pos() {
            let tt = t_of(at.x).clamp(0., len);
            if r.drag_started() || (r.clicked() && s.drag.is_none()) {
                s.drag = Some(if near(x0, at) { Drag::From } else if near(x1, at) { Drag::To } else if at.x > x0 && at.x < x1 { Drag::Move(tt - o.from) } else if at.x < x0 { Drag::From } else { Drag::To });
            }
            let tol = 10. / track.width() as f64 * len;
            match s.drag {
                Some(Drag::From) => out.push(Act::Clip(Some(snap(tt, &marks, tol)), None)),
                Some(Drag::To) => out.push(Act::Clip(None, Some(snap(tt, &marks.iter().map(|m| m + 0.4).collect::<Vec<_>>(), tol)))),
                Some(Drag::Move(g)) => {
                    let from = snap(tt - g, &marks, tol);
                    out.push(Act::Clip(Some(from), Some(from + o.to - o.from)));
                }
                None => {}
            }
            if r.clicked() {
                s.drag = None;
            }
        }
        if r.drag_stopped() {
            s.drag = None;
        }

        // the line under it all (the system's face, 14 px, the ink at 53 %), then its buttons from the right: Close, Copy,
        // Save picture, and Save video (a pill: dimmed, and how far it's got, while it's made)
        let making = s.video.as_ref().map(|v| v.1);
        let video_words = making.map_or("Save video".to_string(), |pc| format!("Making… {pc}%"));
        let btns = [("story-close", "Close", Act::Close, false), ("story-copy", "Copy", Act::Copy, false), ("story-pic", "Save picture", Act::Picture, false), ("story-video", video_words.as_str(), Act::Video, true)];
        let bw_of = |words: &str, pill: bool| if pill { lbl(words, th.bg).w(500.).css_width(&p) + 40. } else { lbl(words, th.ink).css_width(&p) };
        // (22 apart; a phone: closer, 8 at least, so all of them stay in the panel — the note then only where it has room)
        let gap = if crate::ui::phone_now(&ctx) { ((l.foot.width() - btns.iter().map(|b| bw_of(b.1, b.3)).sum::<f32>()) / (btns.len() as f32 - 1.)).clamp(8., 22.) } else { 22. };
        let all_w: f32 = btns.iter().map(|b| bw_of(b.1, b.3) + gap).sum::<f32>() - gap;
        let ui_face = ctx.fonts(|f| f.definitions().families.contains_key(&egui::FontFamily::Name("ui".into())));
        let family = if ui_face { egui::FontFamily::Name("ui".into()) } else { egui::FontFamily::Proportional };
        let mut job = egui::text::LayoutJob::single_section(s.note.clone(), egui::TextFormat { font_id: egui::FontId::new(13., family), color: th.ink(0.53), line_height: Some(18.), ..Default::default() });
        job.wrap.max_width = (l.foot.width() - all_w - 24.).max(40.);
        job.wrap.max_rows = 2;
        let note = ctx.fonts_mut(|f| f.layout_job(job));
        if gap == 22. || l.foot.width() - all_w - 24. >= 80. {
            p.galley(pos2(l.foot.left(), l.foot.center().y - note.size().y / 2.), note, th.ink(0.53));
        }
        let mut x = l.foot.right() - all_w;
        let cy = l.foot.center().y;
        for (id, words, act, pill) in btns {
            let aw = bw_of(words, pill);
            let hit = if pill {
                let pr = Rect::from_min_size(pos2(x, cy - 19.4), vec2(aw, 38.8));
                let hit = ui::hit(ui, id, pr, words);
                let mut pp = p.clone();
                pp.multiply_opacity(if making.is_some() { 0.55 } else { 1. });
                match look::button(&pp, &th, pr, B::Pill, false, 0., making.is_none()) {
                    Some(k) => {
                        k.words(&pp, lbl(words, th.bg).w(500.), pr.center(), Align2::CENTER_CENTER);
                    }
                    None => crate::pages::pill(&pp, &th, pr, words),
                }
                hit.clicked() && making.is_none()
            } else {
                link(ui, &p, id, pos2(x, cy), words, th.ink).clicked()
            };
            if hit {
                out.push(act);
            }
            x += aw + gap;
        }
        acts.extend(out.into_iter().map(crate::Act::Story));
        // (what's left of the keys is no one's behind it — the picker's, when it's open over it)
        if !picker {
            ctx.input_mut(|i| i.events.retain(|e| !matches!(e, egui::Event::Key { .. } | egui::Event::Text(_))));
        }
    }
}
