// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// Island picture's editor (Settings › Island picture › Edit, and at once when one's chosen): the picture under the
// island's shape, to move (dragged), zoom (the wheel, a pinch, or − and +) and turn (a quarter at a time, or tilted a
// little) — the user's word, 15 Dec: "make it so that i can like crop or rotate or zoom in or out the image i want for
// the dynamic island too". Across or standing — the user's word, 15 Dec: "make it so that it will show both for
// horizontal and vertical so the image will be always good and even for when it is small and when it is big" —: each
// its own crop (the open island and the shut one across; the shut one up a side, standing), the small one shown beside
// the big as it is. Zoomed out below filling it ("i can't go below 100%"), its soft copy fills round it, as on the
// island. The island on the screen follows as it changes; Done (or Esc) shuts it, Reset puts it back. Outside the
// island's shape the picture is dimmed, as it's cut there.
// A library folder's picture has the same editor — the user's word, 16 Dec: "make it so that we have the same image
// editor for the folders like the dynamic island" —: its frame the folder's front (a CD's round, a classic tile's
// square: Settings › Tiles), the folder itself beside it as it will be, and in the library behind (folderpics.rs).
use super::{crop_fit, Crop, Msg, NO_CROP, ZOOM};
use crate::screen::Cx;
use crate::ui::{self, fade, lbl, txt, Fam, Th};
use crate::App;
use eframe::egui::{self, pos2, vec2, Align2, Color32, Pos2, Rect, Stroke, Vec2};
use std::f32::consts::{FRAC_PI_2, PI};

/// The editor while it's open: the picture, as sharp as it shows it, and its soft copy, with their sizes; the crops as
/// they're being made (across, standing) — not rounded as they're kept, so a slow drag or a slow zoom is never lost
/// between frames —, and which is shown.
pub struct Edit {
    tex: egui::TextureHandle,
    soft: egui::TextureHandle,
    size: (f32, f32),
    soft_size: (f32, f32),
    crop: [Crop; 2],
    stand: bool,
    folder: Option<crate::folderpics::Edited>, // (a folder's picture, not the island's)
}

// (the dimming outside the island's shape: the picture at 35 % — as a black of .65 over it)
const DIM: u8 = 90;

// The island's shapes, as they're filled — width, height, its corners' rounding: open, and shut across (stood up a side,
// the same turned). The Floating look's: OPEN_W by OPEN_H, 42 round; its pill as wide as a song's name makes it (240
// here), 18 round. The Edge look's: E_OPEN, 24 round; E_SHUT, 15 round. Each frame is that shape, so what's framed is what
// the island shows.
const FLOATING: [(f32, f32, f32); 2] = [(380., 212., 42.), (240., 36., 18.)];
const EDGE: [(f32, f32, f32); 2] = [(420., 150., 24.), (190., 30., 15.)];

/// The picture as the editor shows it: 1600 across its longer side at most — sharper than the editor shows it.
pub(super) fn for_editor(img: image::DynamicImage) -> image::RgbaImage {
    let img = if img.width().max(img.height()) > 1600 { img.resize(1600, 1600, image::imageops::FilterType::Triangle) } else { img };
    img.to_rgba8()
}

impl App {
    /// The editor opened on the island's picture (none chosen: said so) — read on a thread of its own (a big picture
    /// takes a moment), opened as it comes: island_edit_show.
    pub(crate) fn island_edit_open(&mut self) {
        let what = self.island_ours();
        let path = self.store.get(if what == "Island video" { "netherflow.islandvidpic" } else { "netherflow.islandpic" }).to_string(); // (a video: its clear frame)
        if path.is_empty() {
            return self.say(format!("{what}: choose one first"));
        }
        let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
        std::thread::spawn(move || {
            let img = std::fs::read(&path).ok().and_then(|b| crate::edges::read_picture(&b)).map(for_editor);
            let _ = tx.send(crate::Msg::Island(Msg::Edit(None, img.ok_or_else(|| format!("{what}: it couldn't be read")))));
            ctx.request_repaint();
        });
    }

    /// The editor opened on this picture (the island's, as read for it), across.
    pub(super) fn island_edit_show(&mut self, rgba: image::RgbaImage) {
        let crop = [self.island_crop(false), self.island_crop(true)];
        self.edit_show(&rgba, crop, None);
        self.note(format!("island edit open | {}x{} | {}", rgba.width(), rgba.height(), if self.island.edge { "edge" } else { "floating" }));
    }

    /// The editor opened on this picture, its crop as it is: the island's, or a folder's.
    pub(crate) fn edit_show(&mut self, rgba: &image::RgbaImage, crop: [Crop; 2], folder: Option<crate::folderpics::Edited>) {
        let size = [rgba.width() as usize, rgba.height() as usize];
        // (its soft copy: 24 across its longer side, drawn out smooth — as the island's own)
        let k = 24. / size[0].max(size[1]).max(1) as f32;
        let small = image::imageops::resize(rgba, ((size[0] as f32 * k).round() as u32).max(1), ((size[1] as f32 * k).round() as u32).max(1), image::imageops::FilterType::Triangle);
        let ss = [small.width() as usize, small.height() as usize];
        let tex = self.ctx.load_texture("island-edit", egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw()), egui::TextureOptions::LINEAR);
        let soft = self.ctx.load_texture("island-edit-soft", egui::ColorImage::from_rgba_unmultiplied(ss, small.as_raw()), egui::TextureOptions::LINEAR);
        self.island.edit = Some(Edit { tex, soft, size: (size[0] as f32, size[1] as f32), soft_size: (ss[0] as f32, ss[1] as f32), crop, stand: false, folder });
    }

    /// The frame's start, the editor open: the wheel is its own (nothing under it scrolls with it).
    pub fn edit_wheel(&mut self, ctx: &egui::Context) {
        self.island.edit_wheel = if self.island.edit.is_some() { ctx.input_mut(|i| std::mem::take(&mut i.smooth_scroll_delta)).y } else { 0. };
    }

    /// Each frame (screen.rs, over everything): the editor, while it's open.
    pub fn island_edit(&mut self, ui: &mut egui::Ui, c: &Cx) {
        let Some(mut e) = self.island.edit.take() else { return };
        let (tex, soft, (iw, ih), ss, stand, was) = (e.tex.id(), e.soft.id(), e.size, e.soft_size, e.stand, e.crop[e.stand as usize]);
        let (ctx, th, w, h, p) = (c.ctx.clone(), c.th, c.w, c.h, c.p.clone());
        let mut crop = was;
        let [open, shut] = if self.island.edge { EDGE } else { FLOATING };
        let ui = &mut self.kbd_modal(ui, "island-edit");
        let all = Rect::from_min_size(Pos2::ZERO, vec2(w, h));
        let back = ui.interact(all, egui::Id::unique("island-edit-back"), egui::Sense::click_and_drag()); // (nothing under it takes a press)
        p.rect_filled(all, 0., Color32::from_black_alpha(140));

        // the card: its name and the two crops' switch, the stage — the picture, the island's shapes over it —, its buttons
        let cw = (w - 32.).min(660.);
        let sh = (h - 200.).clamp(240., 380.);
        let card = Rect::from_center_size(pos2(w / 2., h / 2.), vec2(cw, 16. + 26. + 12. + sh + 16. + 34. + 16.));
        crate::pages::shadow(&p, card, 16., 30., 80., 0.6);
        p.rect_filled(card, 16., fade(th.bg, 0.97));
        p.rect_stroke(card, 16., Stroke::new(1., th.hair()), egui::StrokeKind::Inside);
        ui.interact(card, egui::Id::unique("island-edit-card"), egui::Sense::click()); // (a press on the card isn't one outside it)
        lbl(if e.folder.is_some() { "Folder picture" } else { self.island_ours() }, th.a).paint(&p, pos2(card.left() + 20., card.top() + 29.), Align2::LEFT_CENTER);
        let mut right = card.right() - 16.;
        let mut turn_to = None;
        for (words, on) in [("Standing", true), ("Across", false)].into_iter().filter(|_| e.folder.is_none()) {
            let bw = txt(words, 11., Fam::Mono, th.ink).width(&p) + 32.;
            right -= bw;
            if pill(ui, &p, &th, Rect::from_min_size(pos2(right, card.top() + 13.), vec2(bw, 32.)), words, words, stand == on) && stand != on {
                turn_to = Some(on);
            }
            right -= 8.;
        }
        let stage = Rect::from_min_size(pos2(card.left() + 16., card.top() + 54.), vec2(cw - 32., sh));
        p.rect_filled(stage, 10., Color32::from_gray(8));

        // the frames: across, the open island as big as fits and the shut one under it as it is; standing, the shut one
        // stood up, big, and as it is beside it
        let (big, small, small_r, rad) = if e.folder.is_some() {
            // (a folder: its front — or the CD, the tile — as big as fits, the folder itself beside it)
            let (fh, fr) = crate::folderpics::shape(self.tiles_look());
            let one = (0.25 * stage.width()).clamp(64., 150.).min(0.8 * sh);
            let fw = (0.5 * stage.width()).min(0.84 * sh / fh);
            let left = stage.center().x - (fw + 0.07 * stage.width() + one) / 2.;
            let b = Rect::from_min_size(pos2(left, stage.center().y - fh * fw / 2.), vec2(fw, fh * fw));
            (b, Rect::from_min_size(pos2(b.right() + 0.07 * stage.width(), stage.center().y - one / 2.), Vec2::splat(one)), 0., fr * fw)
        } else if stand {
            let (fw, fh, fr) = (shut.1, shut.0, shut.2);
            let s = (0.84 * sh / fh).min(0.3 * stage.width() / fw);
            let b = Rect::from_center_size(stage.center() - vec2(56., 0.), vec2(fw * s, fh * s));
            (b, Rect::from_center_size(pos2(b.right() + 56. + fw, stage.center().y), vec2(fw, fh)), fr, fr * s)
        } else {
            let (fw, fh, fr) = open;
            let room = sh - shut.1 - 40.;
            let s = (0.74 * stage.width() / fw).min(0.84 * room / fh);
            let b = Rect::from_center_size(pos2(stage.center().x, stage.top() + room / 2. + 6.), vec2(fw * s, fh * s));
            (b, Rect::from_center_size(pos2(stage.center().x, stage.bottom() - 20. - shut.1 / 2.), vec2(shut.0, shut.1)), shut.2, fr * s)
        };
        let frame = Rect::from_min_max(big.min.round(), big.max.round());
        let (small, rad) = (Rect::from_min_max(small.min.round(), small.max.round()), rad.round());
        let bx = |r: Rect| (r.left(), r.top(), r.width(), r.height());

        // moved by the pointer — the picture follows it: the point at the middle goes back the other way, in the
        // picture's own pixels —, zoomed by the wheel or a pinch about the middle
        let drag = ui.interact(stage, egui::Id::unique("island-edit-stage"), egui::Sense::drag());
        let (m, _) = crop_fit((iw, ih), bx(frame), crop);
        let k = m[0].hypot(m[1]).max(1e-6);
        let (cs, sn) = (m[0] / k, m[1] / k);
        if drag.dragged() {
            let d = drag.drag_delta();
            crop[0] -= (d.x * cs + d.y * sn) / k / iw;
            crop[1] -= (-d.x * sn + d.y * cs) / k / ih;
        }
        if drag.hovered() || drag.dragged() {
            let pinch = ctx.input(|i| i.zoom_delta());
            crop[2] = (crop[2] * pinch * (self.island.edit_wheel * 0.0025).exp()).clamp(ZOOM.0, ZOOM.1);
        }

        // its buttons, along the card's foot: zoom out and in, turn a quarter either way, tilt 5° either way; Reset, Done
        let by = stage.bottom() + 16.;
        let mut x = card.left() + 16.;
        let mut done = false;
        for (words, say) in [("−", "Zoom out"), ("+", "Zoom in"), ("Turn left", "Turn left"), ("Turn right", "Turn right"), ("Tilt −", "Tilt left"), ("Tilt +", "Tilt right")] {
            let bw = if words.len() <= 3 { 34. } else { txt(words, 11., Fam::Mono, th.ink).width(&p) + 28. };
            if pill(ui, &p, &th, Rect::from_min_size(pos2(x, by), vec2(bw, 34.)), say, words, false) {
                match say {
                    "Zoom out" => crop[2] = (crop[2] / 1.25).max(ZOOM.0),
                    "Zoom in" => crop[2] = (crop[2] * 1.25).min(ZOOM.1),
                    "Turn left" => crop[3] -= 90.,
                    "Turn right" => crop[3] += 90.,
                    "Tilt left" => crop[3] -= 5.,
                    _ => crop[3] += 5.,
                }
            }
            x += bw + 8.;
        }
        let mut right = card.right() - 16.;
        for words in ["Done", "Reset"] {
            let bw = txt(words, 11., Fam::Mono, th.ink).width(&p) + 32.;
            right -= bw;
            if pill(ui, &p, &th, Rect::from_min_size(pos2(right, by), vec2(bw, 34.)), words, words, false) {
                match words {
                    "Done" => done = true,
                    _ => crop = NO_CROP,
                }
            }
            right -= 8.;
        }
        crop[3] = crop[3].rem_euclid(360.);
        // (its point kept where the island stays filled — or, zoomed out, the picture in its middle —: as crop_fit leaves it)
        let (m, (u, v)) = crop_fit((iw, ih), bx(frame), crop);
        (crop[0], crop[1]) = (u, v);
        e.crop[stand as usize] = crop;
        e.stand = turn_to.unwrap_or(stand);
        match &e.folder {
            Some(f) if crop != was => self.folderpics_live(f, crop), // (the folder as it will be: here, and in the library)
            None if crop != was => self.island_crop_set(crop, stand), // (kept — rounded —, and the island on the screen with it)
            _ => {}
        }

        // the picture: dimmed on the stage, as it is within the island's shapes — its soft copy round it where it doesn't
        // fill them —, the corners their shapes cut off dimmed too
        let quad = |m: [f32; 6], tex: egui::TextureId, (w, h): (f32, f32), tint: Color32| {
            let at = |x: f32, y: f32| pos2(x * m[0] + y * m[2] + m[4], x * m[1] + y * m[3] + m[5]);
            let mut mesh = egui::Mesh::with_texture(tex);
            for (q, uv) in [(at(0., 0.), pos2(0., 0.)), (at(w, 0.), pos2(1., 0.)), (at(w, h), pos2(1., 1.)), (at(0., h), pos2(0., 1.))] {
                mesh.vertices.push(egui::epaint::Vertex { pos: q, uv, color: tint });
            }
            mesh.indices = vec![0, 1, 2, 0, 2, 3];
            egui::Shape::mesh(mesh)
        };
        let filled = |r: Rect, m: [f32; 6]| {
            let (sm, _) = crop_fit(ss, bx(r), [crop[0], crop[1], 1., crop[3]]);
            p.with_clip_rect(r).add(quad(sm, soft, ss, Color32::from_gray(153))); // (as on the island: at .6 over black)
            p.with_clip_rect(r).add(quad(m, tex, (iw, ih), Color32::WHITE));
        };
        p.with_clip_rect(stage).add(quad(m, tex, (iw, ih), Color32::from_gray(DIM)));
        corners(&p, stage, 10., fade(th.bg, 0.97)); // (the stage's own round corners, the card's colour over them)
        filled(frame, m);
        corners(&p, frame, rad, Color32::from_black_alpha(255 - DIM)); // (as the dimmed picture: 35 % of it showing)
        p.rect_stroke(frame, rad, Stroke::new(1.5, Color32::WHITE), egui::StrokeKind::Outside);
        if let Some(f) = &e.folder {
            p.rect_filled(small.expand(0.12 * small.width()), 12., Color32::from_gray(8));
            self.folderpics_tile(&ctx, &p, &th, small, f);
        } else {
            // (the small one, as it is: the stage's dark round it)
            p.rect_filled(small.expand(6.), small_r + 6., Color32::from_gray(8));
            filled(small, crop_fit((iw, ih), bx(small), crop).0);
            corners(&p, small, small_r, Color32::from_gray(8));
            p.rect_stroke(small, small_r, Stroke::new(1., Color32::from_white_alpha(140)), egui::StrokeKind::Outside);
        }
        // (how to, small, in the stage's top corner; how it is now, its zoom and turn, in its other)
        txt("Drag to move | Scroll to zoom", 10.5, Fam::Mono, Color32::from_white_alpha(150)).paint(&p, stage.left_top() + vec2(12., 12.), Align2::LEFT_TOP);
        txt(&format!("{:.0}% | {:.0}°", crop[2] * 100., crop[3]), 10.5, Fam::Mono, Color32::from_white_alpha(150)).paint(&p, stage.right_bottom() + vec2(-12., -12.), Align2::RIGHT_BOTTOM);

        let esc = ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
        if !(done || esc || back.clicked()) {
            self.island.edit = Some(e);
        } else if let Some(f) = e.folder {
            self.folderpics_edited(f, crop);
        } else {
            self.note(format!("island edit done | {:.2},{:.2} {:.2}x {:.0}°{}", crop[0], crop[1], crop[2], crop[3], if stand { " | standing" } else { "" }));
        }
    }
}

// a box's four corners outside its round ones (radius `rad`), painted over in `col`
pub(crate) fn corners(p: &egui::Painter, r: Rect, rad: f32, col: Color32) {
    let mut cut = egui::Mesh::default();
    for (corner, a0) in [(r.left_top(), PI), (r.right_top(), 1.5 * PI), (r.right_bottom(), 0.), (r.left_bottom(), FRAC_PI_2)] {
        let mid = pos2(corner.x + if corner.x < r.center().x { rad } else { -rad }, corner.y + if corner.y < r.center().y { rad } else { -rad });
        let base = cut.vertices.len() as u32;
        cut.colored_vertex(corner, col);
        for i in 0..=16 {
            let a = a0 + i as f32 / 16. * FRAC_PI_2;
            cut.colored_vertex(mid + rad * vec2(a.cos(), a.sin()), col);
        }
        for i in 0..16 {
            cut.add_triangle(base, base + 1 + i, base + 2 + i);
        }
    }
    p.add(egui::Shape::mesh(cut));
}

// one of its buttons: a pill with a thin line, lit in the mood's colour as the pointer's over it (.2 s) — `on`, filled in
// it (the switch's half that's shown); `say` its name for the tests and the keys, `words` what it shows; pressed: true
pub(crate) fn pill(ui: &mut egui::Ui, p: &egui::Painter, th: &Th, r: Rect, say: &str, words: &str, on: bool) -> bool {
    let hr = ui::hit(ui, &format!("island-edit {say}"), r, say);
    let lit = ui.ctx().animate_bool_with_time(egui::Id::unique(("island-edit-h", say)), hr.hovered(), crate::cursor::secs(0.2));
    let ink = crate::themes::look::bead(p, th, r, on, lit, true).unwrap_or_else(|| {
        p.rect_filled(r, crate::themes::look::ends(r), fade(th.a, if on { 0.24 } else { 0.14 * lit }));
        p.rect_stroke(r, crate::themes::look::ends(r), Stroke::new(1., if on { th.a } else { ui::mix(th.hair(), th.a, lit) }), egui::StrokeKind::Inside);
        if on { th.a } else { ui::mix(th.ink, th.a, lit) }
    });
    txt(words, 11., Fam::Mono, ink).paint(p, r.center(), Align2::CENTER_CENTER);
    hr.clicked()
}
