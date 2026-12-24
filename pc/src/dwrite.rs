// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// The letters as Chromium draws the page's, on Windows: each glyph egui needs drawn by DirectWrite the way Skia asks it
// for a page's grayscale text (SkScalerContext_DW: ClearType coverage, its three colours averaged; the symmetric natural
// mode, grid fitting on; the glyph at its quarter pixel), put in egui's atlas through epaint's one way in (vendor/epaint:
// set_outline_glyph_rasterizer). Light letters on a dark page then take Chromium's weight (its coverage to the power
// 1/2.2, measured on Settings: the page's pixels to a level or two); dark ones on a light page as they come.
// Off Windows, or a face DirectWrite won't take: egui's own, as before. NF_DW=off: egui's own on Windows too (to compare).

/// From now on, glyphs are drawn by DirectWrite (Windows; once, at the start: fonts.rs).
pub fn install() {
    #[cfg(windows)]
    if on() {
        eframe::epaint::text::set_outline_glyph_rasterizer(win::glyph);
    }
}

#[cfg(windows)]
fn on() -> bool {
    std::env::var("NF_DW").map_or(true, |v| v != "off")
}

/// How a glyph's coverage becomes its alpha in the atlas, for light letters on a dark page or (`paper`) dark ones on a
/// light page (fonts.rs, as a theme comes on).
pub fn transfer(paper: bool) -> eframe::epaint::FontColorTransferFunction {
    use eframe::epaint::FontColorTransferFunction as F;
    #[cfg(windows)]
    if on() {
        return if paper { F::Off } else { F::Gamma(1. / 2.2) };
    }
    // (egui's own coverage: as full as the page's measured on Settings — crisp, 6 Dec)
    if paper { F::Off } else { F::Gamma(0.35) }
}

#[cfg(windows)]
mod win {
    use eframe::epaint::text::{GlyphBitmap, OutlineGlyphRequest};
    use eframe::epaint::{vec2, Color32, ColorImage};
    use std::cell::RefCell;
    use std::collections::HashMap;
    use windows::Win32::Graphics::DirectWrite::*;

    // a file's key: how long it is, a hash of its first bytes (its tables' list, their checksums in it), the face in it
    type File = (usize, u64, u32);

    struct Dw {
        f: IDWriteFactory6,
        loader: IDWriteInMemoryFontFileLoader,
        files: HashMap<File, Option<IDWriteFontResource>>, // (each a copy of its bytes, made once: a theme put on again finds it)
        faces: HashMap<(File, Vec<(u32, u32)>), Option<IDWriteFontFace>>, // (and each variation of it)
    }

    thread_local! {
        // (each thread that lays out words its own: DirectWrite's objects stay on the thread that made them)
        static DW: RefCell<Option<Option<Dw>>> = const { RefCell::new(None) };
    }

    pub fn glyph(r: &OutlineGlyphRequest<'_>) -> Option<GlyphBitmap> {
        DW.with(|d| d.borrow_mut().get_or_insert_with(|| Dw::new().ok()).as_mut()?.glyph(r))
    }

    impl Dw {
        fn new() -> windows::core::Result<Self> {
            let f: IDWriteFactory6 = unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_ISOLATED)? };
            let loader = unsafe { f.CreateInMemoryFontFileLoader()? };
            unsafe { f.RegisterFontFileLoader(&loader)? };
            Ok(Self { f, loader, files: HashMap::new(), faces: HashMap::new() })
        }

        fn face(&mut self, r: &OutlineGlyphRequest<'_>) -> Option<IDWriteFontFace> {
            let data = r.font_data;
            let head = {
                use std::hash::{Hash, Hasher};
                let mut h = std::collections::hash_map::DefaultHasher::new();
                data[..data.len().min(1024)].hash(&mut h);
                h.finish()
            };
            let file = (data.len(), head, r.face_index);
            let coords: Vec<(u32, u32)> = r.coords.iter().map(|(t, v)| (u32::from_le_bytes(t.to_be_bytes()), v.to_bits())).collect();
            let key = (file, coords);
            if let Some(f) = self.faces.get(&key) {
                return f.clone();
            }
            let (f, loader) = (&self.f, &self.loader);
            let res = self
                .files
                .entry(file)
                .or_insert_with(|| {
                    // (the bytes copied by DirectWrite where no owner is given; a font mapped from its file and kept while
                    // the app runs — the user's own SF Pro, Windows' emoji —: read where it is, an empty stream of its own
                    // given as its owner (nothing that holds DirectWrite back), so none of it is copied — fonts.rs: pinned)
                    let owner = crate::fonts::pinned(data).then(|| unsafe { windows::Win32::UI::Shell::SHCreateMemStream(None) }).flatten().and_then(|s| windows::core::Interface::cast::<windows::core::IUnknown>(&s).ok());
                    let file = unsafe { loader.CreateInMemoryFontFileReference(f, data.as_ptr().cast(), data.len() as u32, owner.as_ref()) }.ok()?;
                    unsafe { f.CreateFontResource(&file, r.face_index) }.ok()
                })
                .clone();
            let axes: Vec<DWRITE_FONT_AXIS_VALUE> = key.1.iter().map(|&(t, v)| DWRITE_FONT_AXIS_VALUE { axisTag: DWRITE_FONT_AXIS_TAG(t), value: f32::from_bits(v) }).collect();
            let made = res.and_then(|res| unsafe { res.CreateFontFace(DWRITE_FONT_SIMULATIONS_NONE, &axes) }.ok()).and_then(|face: IDWriteFontFace5| windows::core::Interface::cast(&face).ok());
            self.faces.insert(key, made.clone());
            made
        }

        fn glyph(&mut self, r: &OutlineGlyphRequest<'_>) -> Option<GlyphBitmap> {
            if !(1. ..=1024.).contains(&r.size_px) || r.glyph_id > u16::MAX as u32 {
                return None;
            }
            let face = self.face(r)?;
            let ids = [r.glyph_id as u16];
            let advances = [0f32];
            let run = DWRITE_GLYPH_RUN {
                fontFace: std::mem::ManuallyDrop::new(Some(face)),
                fontEmSize: r.size_px,
                glyphCount: 1,
                glyphIndices: ids.as_ptr(),
                glyphAdvances: advances.as_ptr(),
                glyphOffsets: std::ptr::null(),
                isSideways: false.into(),
                bidiLevel: 0,
            };
            let a = unsafe { self.f.CreateGlyphRunAnalysis(&run, None, DWRITE_RENDERING_MODE1_NATURAL_SYMMETRIC, DWRITE_MEASURING_MODE_NATURAL, DWRITE_GRID_FIT_MODE_ENABLED, DWRITE_TEXT_ANTIALIAS_MODE_CLEARTYPE, r.x_offset_px, 0.) };
            drop(std::mem::ManuallyDrop::into_inner(run.fontFace));
            let a = a.ok()?;
            let b = unsafe { a.GetAlphaTextureBounds(DWRITE_TEXTURE_CLEARTYPE_3x1) }.ok()?;
            let (w, h) = ((b.right - b.left).max(0) as usize, (b.bottom - b.top).max(0) as usize);
            if w == 0 || h == 0 {
                return None; // (nothing to draw — a space — or nothing DirectWrite could: egui's own then)
            }
            let mut rgb = vec![0u8; w * h * 3];
            unsafe { a.CreateAlphaTexture(DWRITE_TEXTURE_CLEARTYPE_3x1, &b, &mut rgb) }.ok()?;
            // (a pixel's three as one grey, white premultiplied: Skia's RGBToA8)
            let px = rgb.chunks_exact(3).map(|p| ((p[0] as u32 + p[1] as u32 + p[2] as u32) / 3) as u8).map(|c| Color32::from_rgba_premultiplied(c, c, c, c)).collect();
            Some(GlyphBitmap { image: ColorImage::new([w, h], px), offset_px: vec2(b.left as f32, b.top as f32), is_color: false })
        }
    }
}
