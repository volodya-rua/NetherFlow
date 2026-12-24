// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// The overlay words' true outline and soft shadow (Overlay text edge: Outline, Shadow — win.rs draws the rest), made from
// the letters' own shapes instead of copies of the words moved round them: the outline is DirectWrite's outline of each
// glyph as the line lays them out, filled and stroked round, the edge's width outside them (round at every corner, the
// same width all round); the shadow is those shapes drawn once in the edge's colour, blurred by Direct2D's own Gaussian,
// and kept as a picture laid under the words, down and a little right. A line's shapes are made as it's first drawn and
// kept while it's out.

use super::Look;
use std::cell::RefCell;
use std::ffi::c_void;
use windows::core::{implement, ComObject, IUnknown, IUnknownImpl, Interface, Ref, Result, BOOL};
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows_numerics::Matrix3x2;

pub use super::shadow_of; // (the soft shadow's place and softness: overlay.rs's, where box_need makes room for it)

// the shadow's strength where it's darkest: the copies' where their five met (1 - 0.7⁵), as it always was
const DARK: f32 = 0.832;

// what DirectWrite lays out, as outlines: each run of glyphs in its own font's outlines, moved to where it sits
#[implement(IDWriteTextRenderer)]
struct Outliner {
    f: ID2D1Factory,
    runs: RefCell<Vec<Option<ID2D1Geometry>>>,
}

impl IDWritePixelSnapping_Impl for Outliner_Impl {
    fn IsPixelSnappingDisabled(&self, _: *const c_void) -> Result<BOOL> {
        Ok(true.into())
    }
    fn GetCurrentTransform(&self, _: *const c_void, t: *mut DWRITE_MATRIX) -> Result<()> {
        unsafe { *t = DWRITE_MATRIX { m11: 1., m12: 0., m21: 0., m22: 1., dx: 0., dy: 0. } };
        Ok(())
    }
    fn GetPixelsPerDip(&self, _: *const c_void) -> Result<f32> {
        Ok(1.)
    }
}

impl IDWriteTextRenderer_Impl for Outliner_Impl {
    fn DrawGlyphRun(&self, _: *const c_void, x: f32, y: f32, _: DWRITE_MEASURING_MODE, run: *const DWRITE_GLYPH_RUN, _: *const DWRITE_GLYPH_RUN_DESCRIPTION, _: Ref<IUnknown>) -> Result<()> {
        unsafe {
            let run = &*run;
            let Some(face) = run.fontFace.as_ref() else { return Ok(()) };
            let path = self.f.CreatePathGeometry()?;
            let sink = path.Open()?;
            sink.SetFillMode(D2D1_FILL_MODE_WINDING); // (a letter's holes are holes)
            face.GetGlyphRunOutline(run.fontEmSize, run.glyphIndices, Some(run.glyphAdvances), Some(run.glyphOffsets), run.glyphCount, run.isSideways.as_bool(), run.bidiLevel % 2 == 1, &sink)?;
            sink.Close()?;
            let moved = self.f.CreateTransformedGeometry(&path, &Matrix3x2::translation(x, y))?;
            self.runs.borrow_mut().push(Some(moved.cast()?));
        }
        Ok(())
    }
    fn DrawUnderline(&self, _: *const c_void, _: f32, _: f32, _: *const DWRITE_UNDERLINE, _: Ref<IUnknown>) -> Result<()> {
        Ok(())
    }
    fn DrawStrikethrough(&self, _: *const c_void, _: f32, _: f32, _: *const DWRITE_STRIKETHROUGH, _: Ref<IUnknown>) -> Result<()> {
        Ok(())
    }
    // (the "…" of a line cut short: its own glyphs, told back through this)
    fn DrawInlineObject(&self, ctx: *const c_void, x: f32, y: f32, o: Ref<IDWriteInlineObject>, sideways: BOOL, rtl: BOOL, fx: Ref<IUnknown>) -> Result<()> {
        match o.as_ref() {
            Some(o) => unsafe { o.Draw(Some(ctx), &self.to_interface::<IDWriteTextRenderer>(), x, y, sideways.as_bool(), rtl.as_bool(), fx.as_ref()) },
            None => Ok(()),
        }
    }
}

/// A laid out line's glyphs as one shape, where they sit in its layout (None: it has none, or they couldn't be had).
pub unsafe fn outline(f: &ID2D1Factory, t: &IDWriteTextLayout) -> Option<ID2D1Geometry> {
    let o = ComObject::new(Outliner { f: f.clone(), runs: RefCell::new(Vec::new()) });
    t.Draw(None, &o.to_interface::<IDWriteTextRenderer>(), 0., 0.).ok()?;
    let runs = o.runs.take();
    if runs.is_empty() {
        return None;
    }
    f.CreateGeometryGroup(D2D1_FILL_MODE_WINDING, &runs).ok()?.cast().ok()
}

// the soft shadow's picture: shape `g` filled in colour `c`, blurred at σ (in the window's units), on a picture `scale`
// pixels to a unit, with room for the blur all round — and where its top left sits in the layout, how big it is
unsafe fn blurred(rt: &ID2D1RenderTarget, g: &ID2D1Geometry, sigma: f32, c: [f32; 3], scale: f32) -> Option<(ID2D1Bitmap, D2D_RECT_F)> {
    let b = g.GetBounds(None).ok()?;
    if b.right <= b.left || b.bottom <= b.top {
        return None;
    }
    let room = (3. * sigma).ceil() + 2.;
    let (left, top) = (b.left.floor() - room, b.top.floor() - room);
    let size = D2D_SIZE_F { width: b.right.ceil() + room - left, height: b.bottom.ceil() + room - top };
    let px = D2D_SIZE_U { width: (size.width * scale).ceil() as u32, height: (size.height * scale).ceil() as u32 };
    let clear = D2D1_COLOR_F { r: 0., g: 0., b: 0., a: 0. };
    let shapes = rt.CreateCompatibleRenderTarget(Some(&size), Some(&px), None, D2D1_COMPATIBLE_RENDER_TARGET_OPTIONS_NONE).ok()?;
    let br = shapes.CreateSolidColorBrush(&D2D1_COLOR_F { r: c[0], g: c[1], b: c[2], a: 1. }, None).ok()?;
    shapes.BeginDraw();
    shapes.Clear(Some(&clear));
    shapes.SetTransform(&Matrix3x2::translation(-left, -top));
    shapes.FillGeometry(g, &br, None::<&ID2D1Brush>);
    shapes.EndDraw(None, None).ok()?;
    let out = rt.CreateCompatibleRenderTarget(Some(&size), Some(&px), None, D2D1_COMPATIBLE_RENDER_TARGET_OPTIONS_NONE).ok()?;
    let cx: ID2D1DeviceContext = out.cast().ok()?;
    let fx = cx.CreateEffect(&CLSID_D2D1GaussianBlur).ok()?;
    fx.SetInput(0, &shapes.GetBitmap().ok()?, false);
    fx.SetValue(D2D1_GAUSSIANBLUR_PROP_STANDARD_DEVIATION.0 as u32, D2D1_PROPERTY_TYPE_FLOAT, &sigma.to_le_bytes()).ok()?;
    fx.SetValue(D2D1_GAUSSIANBLUR_PROP_OPTIMIZATION.0 as u32, D2D1_PROPERTY_TYPE_ENUM, &(D2D1_GAUSSIANBLUR_OPTIMIZATION_QUALITY.0 as u32).to_le_bytes()).ok()?; // (never a smaller copy blurred and grown back)
    out.BeginDraw();
    out.Clear(Some(&clear));
    cx.DrawImage(&fx.GetOutput().ok()?, None, None, D2D1_INTERPOLATION_MODE_LINEAR, D2D1_COMPOSITE_MODE_SOURCE_OVER);
    out.EndDraw(None, None).ok()?;
    Some((out.GetBitmap().ok()?, D2D_RECT_F { left, top, right: left + size.width, bottom: top + size.height }))
}

// a stroke round at every corner and end, as the outline's
unsafe fn round_stroke(f: &ID2D1Factory) -> Option<ID2D1StrokeStyle> {
    let p = D2D1_STROKE_STYLE_PROPERTIES { startCap: D2D1_CAP_STYLE_ROUND, endCap: D2D1_CAP_STYLE_ROUND, dashCap: D2D1_CAP_STYLE_ROUND, lineJoin: D2D1_LINE_JOIN_ROUND, miterLimit: 10., dashStyle: D2D1_DASH_STYLE_SOLID, dashOffset: 0. };
    f.CreateStrokeStyle(&p, None).ok()
}

// a line's shapes, made as it's first drawn: its letters' outline, and its shadow's picture for the width, colour and
// scale it was made at. Its layout is held, so no other comes at its place while it's here.
struct Kept {
    t: IDWriteTextLayout,
    outline: Option<Option<ID2D1Geometry>>,
    shadow: Option<((u32, [u32; 3], u32), Option<(ID2D1Bitmap, D2D_RECT_F)>)>,
}

thread_local! {
    static KEPT: RefCell<Vec<Kept>> = const { RefCell::new(Vec::new()) }; // (the latest first: the lines out now, and the ones just gone)
}

/// The words' edge from their own shapes, Outline or Shadow (as Overlay text edge, its colour and width say): `t` laid
/// out with its top left at `at`, at the words' strength `a`, under the transform and clip in force. False when it's
/// another edge, or the line's shapes couldn't be had: its copies then, as before (win.rs edge()).
pub unsafe fn edge(rt: &ID2D1RenderTarget, br: &ID2D1SolidColorBrush, look: &Look, scale: f32, t: &IDWriteTextLayout, at: (f32, f32), a: f32) -> bool {
    if !matches!(look.edge, 2 | 3) {
        return false;
    }
    KEPT.with(|kept| {
        let mut kept = kept.borrow_mut();
        let i = kept.iter().position(|k| k.t.as_raw() == t.as_raw()).unwrap_or_else(|| {
            kept.insert(0, Kept { t: t.clone(), outline: None, shadow: None });
            kept.truncate(8);
            0
        });
        let k = kept.remove(i);
        kept.insert(0, k);
        let k = &mut kept[0];
        let Ok(f) = rt.GetFactory() else { return false };
        let Some(g) = k.outline.get_or_insert_with(|| outline(&f, t)).clone() else { return false };
        let (w, c) = (look.edge_w, look.edge_rgb);
        let mut m = Matrix3x2::default();
        rt.GetTransform(&mut m);
        if look.edge == 3 {
            // (the shadow: its picture, made for this width, colour and scale, laid under the words at their strength)
            let (dx, dy, sigma) = shadow_of(w);
            let key = (w.to_bits(), c.map(f32::to_bits), scale.to_bits());
            if k.shadow.as_ref().is_none_or(|s| s.0 != key) {
                k.shadow = Some((key, blurred(rt, &g, sigma, c, scale)));
            }
            let Some((pic, r)) = k.shadow.as_ref().and_then(|s| s.1.as_ref()) else { return false };
            rt.SetTransform(&(Matrix3x2::translation(at.0 + dx, at.1 + dy) * m));
            rt.DrawBitmap(pic, Some(r), a * DARK, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None);
            rt.SetTransform(&m);
            return true;
        }
        // (the outline: the letters filled, and stroked twice its width round their edges — its width outside them, in
        // their holes too —; while the words fade, in a layer at their strength, so it's never darker where it meets
        // itself, as the copies' layer made sure)
        // ponytail: stroked afresh each paint — at 120 px 6 wide half the work the copies were, at 64 px 3 wide about a
        // third more; a geometry realization (ID2D1DeviceContext1) would keep the stroke made, if that's ever wanted
        let Some(stroke) = round_stroke(&f) else { return false };
        let fade = a < 0.999;
        rt.SetTransform(&(Matrix3x2::translation(at.0, at.1) * m));
        if fade {
            let all = D2D_RECT_F { left: -1e6, top: -1e6, right: 1e6, bottom: 1e6 };
            rt.PushLayer(&D2D1_LAYER_PARAMETERS { contentBounds: all, maskTransform: Matrix3x2::identity(), opacity: a, ..Default::default() }, None::<&ID2D1Layer>);
        }
        br.SetColor(&D2D1_COLOR_F { r: c[0], g: c[1], b: c[2], a: if fade { 1. } else { a } });
        rt.FillGeometry(&g, br, None::<&ID2D1Brush>);
        rt.DrawGeometry(&g, br, 2. * w, &stroke);
        if fade {
            rt.PopLayer();
        }
        rt.SetTransform(&m);
        true
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::core::w;

    unsafe fn laid(dw: &IDWriteFactory, text: &str, max: f32, rtl: bool) -> IDWriteTextLayout {
        let f = dw.CreateTextFormat(w!("Arial"), None, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, 40., w!("en-us")).unwrap();
        f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP).unwrap();
        if rtl {
            f.SetReadingDirection(DWRITE_READING_DIRECTION_RIGHT_TO_LEFT).unwrap();
            f.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_TRAILING).unwrap();
        }
        f.SetTrimming(&DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, delimiter: 0, delimiterCount: 0 }, &dw.CreateEllipsisTrimmingSign(&f).unwrap()).unwrap();
        let t: Vec<u16> = text.encode_utf16().collect();
        dw.CreateTextLayout(&t, &f, max, 80.).unwrap()
    }

    // the outline is where the letters' ink is, as DirectWrite measures it — a line read right to left too —; stroked
    // round them it grows by the edge's width each way; a line cut short has its "…" in it; spaces have nothing. The soft
    // shadow lies down and a little right, softer the wider the edge
    #[test]
    fn outline_follows_the_letters() {
        if !std::path::Path::new("C:/Windows/Fonts/arial.ttf").exists() {
            return;
        }
        unsafe {
            let f: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None).unwrap();
            let dw: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED).unwrap();
            for (text, rtl) in [("Hello, crystal", false), ("שלום עולם", true)] {
                let t = laid(&dw, text, 1000., rtl);
                let b = outline(&f, &t).expect("an outline").GetBounds(None).unwrap();
                let o = t.GetOverhangMetrics().unwrap();
                let ink = (-o.left, -o.top, 1000. + o.right, 80. + o.bottom);
                assert!([b.left - ink.0, b.top - ink.1, b.right - ink.2, b.bottom - ink.3].iter().all(|d| d.abs() < 1.), "{text}: {b:?} {ink:?}");
            }
            let g = outline(&f, &laid(&dw, "Hello", 1000., false)).unwrap();
            let (b, tb) = (g.GetBounds(None).unwrap(), g.GetWidenedBounds(6., &round_stroke(&f).unwrap(), None, 0.25).unwrap());
            for d in [b.left - tb.left, b.top - tb.top, tb.right - b.right, tb.bottom - b.bottom] {
                assert!((d - 3.).abs() < 0.3, "3 px all round: {d}");
            }
            let cut = outline(&f, &laid(&dw, "Crystal clear, crystal clear", 200., false)).unwrap().GetBounds(None).unwrap();
            assert!(cut.right > 200. - 16. && cut.right < 204., "the … at its end: {cut:?}");
            assert!(outline(&f, &laid(&dw, "   ", 1000., false)).is_none_or(|g| g.GetBounds(None).is_ok_and(|b| b.right <= b.left)), "spaces: nothing");
        }
        let (x, y, s) = shadow_of(1.);
        assert!(x > 0. && y > x && s > 0.5);
        assert!(shadow_of(6.).2 > shadow_of(3.).2 && shadow_of(3.).2 > s);
    }
}
