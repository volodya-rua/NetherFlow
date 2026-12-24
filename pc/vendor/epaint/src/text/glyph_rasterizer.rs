// Changed for NetherFlow (see NOTICE): adds the outline-glyph hook (OutlineGlyphRequest, OutlineGlyphRasterizer, set_outline_glyph_rasterizer) after the rasterizer.
use alloc::sync::Arc;

use crate::{
    ColorImage,
    text::{FontFamily, FontPriority},
};

/// Input to a [`GlyphRasterizer`].
pub struct GlyphRasterizerRequest<'a> {
    /// The grapheme cluster to rasterize.
    ///
    /// For a fallback rasterizer ([`FontPriority::Lowest`]) this is a cluster no installed font has.
    /// A priority rasterizer ([`FontPriority::Highest`]) is asked about every cluster.
    pub cluster: &'a str,

    /// The requested font family.
    pub family: &'a FontFamily,

    /// Requested font size in physical pixels.
    pub font_size_px: f32,

    /// Horizontal offset from the pixel grid in physical pixels.
    pub subpixel_offset_px: f32,
}

/// A glyph bitmap, ready to be copied into the glyph atlas.
#[derive(Clone)]
pub struct GlyphBitmap {
    /// Pixels in physical pixels. Coverage glyphs are white with alpha;
    /// color glyphs retain their original colors.
    pub image: ColorImage,

    /// Offset from the glyph origin to the image top-left, in physical pixels.
    pub offset_px: emath::Vec2,

    /// A color glyph (e.g. emoji) that must not be tinted with the text color.
    pub is_color: bool,
}

/// A glyph rasterized by a [`GlyphRasterizer`].
#[derive(Clone)]
pub struct RasterizedGlyph {
    pub bitmap: GlyphBitmap,

    /// Horizontal advance, in physical pixels.
    pub advance_px: f32,
}

/// The callback of a [`GlyphRasterizer`].
type RasterizeFn =
    dyn for<'a> Fn(&GlyphRasterizerRequest<'a>) -> Option<RasterizedGlyph> + Send + Sync;

/// Rasterizes grapheme clusters using something other than the installed fonts,
/// e.g. the browser on web, or your own custom glyphs.
///
/// By default ([`FontPriority::Lowest`]) a rasterizer is a fallback:
/// it is only asked about clusters that no installed font can render,
/// after the [`FontProvider`](crate::text::FontProvider)s have been asked for a font for them.
///
/// With [`FontPriority::Highest`] it is instead asked about every cluster,
/// before any font. Use this to override how specific glyphs look,
/// e.g. to always render `…` your own way.
/// Return `None` quickly for everything you do not want to override.
///
/// Several rasterizers can be installed. Within a priority tier
/// they are asked in the order they were added, and the first to return `Some` wins.
///
/// Results (and failures) are cached per cluster, family, and size,
/// so each rasterizer is asked at most once per such combination.
///
/// Every rasterizer has a [`Self::key`], which makes installing it idempotent:
/// adding one when a rasterizer with the same key is already installed is a no-op.
#[derive(Clone)]
pub struct GlyphRasterizer {
    /// Identifies this rasterizer: two rasterizers with the same key are the same rasterizer.
    ///
    /// Adding one when a rasterizer with this key is already installed is a no-op,
    /// so it is safe to add it every frame.
    /// To swap out an installed rasterizer, replace them all with
    /// e.g. `Context::set_glyph_rasterizers`.
    pub key: Arc<str>,

    /// Rasterize one grapheme cluster.
    ///
    /// Return `None` if this rasterizer does not handle it.
    pub rasterize: Arc<RasterizeFn>,

    /// Is this a fallback ([`FontPriority::Lowest`], the default),
    /// or does it override the installed fonts ([`FontPriority::Highest`])?
    pub priority: FontPriority,
}

impl GlyphRasterizer {
    /// A fallback rasterizer ([`FontPriority::Lowest`]).
    ///
    /// `key` identifies the rasterizer (see [`Self::key`]).
    /// Pick something unique, e.g. a fully qualified name like `"my_crate::MyGlyphs"`.
    ///
    /// See [`Self::with_priority`].
    pub fn new(
        key: impl Into<Arc<str>>,
        rasterize: impl for<'a> Fn(&GlyphRasterizerRequest<'a>) -> Option<RasterizedGlyph>
        + Send
        + Sync
        + 'static,
    ) -> Self {
        Self {
            key: key.into(),
            rasterize: Arc::new(rasterize),
            priority: FontPriority::Lowest,
        }
    }

    /// Should this rasterizer be asked before ([`FontPriority::Highest`])
    /// or after ([`FontPriority::Lowest`]) the installed fonts?
    #[inline]
    pub fn with_priority(mut self, priority: FontPriority) -> Self {
        self.priority = priority;
        self
    }

    /// Add `self` to `rasterizers`, unless one with the same [`Self::key`] is already there.
    ///
    /// Returns `true` if it was added.
    #[doc(hidden)]
    pub fn insert_into(self, rasterizers: &mut Vec<Self>) -> bool {
        if rasterizers.iter().any(|r| r.key == self.key) {
            false
        } else {
            rasterizers.push(self);
            true
        }
    }
}

impl core::fmt::Debug for GlyphRasterizer {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("GlyphRasterizer")
            .field("priority", &self.priority)
            .field("key", &self.key)
            .finish_non_exhaustive()
    }
}

// NetherFlow's change in this file: an outline glyph drawn by the app, in place of the rasterizer
// below — on Windows by DirectWrite, as Chromium draws a page's letters (pc/src/dwrite.rs).

/// An outline glyph to draw, as [`crate::text::FontFace`] would draw it: the face, the glyph, its size, where it sits
/// between pixels and the face's variation (user-space values, as asked: `wght` 300…).
pub struct OutlineGlyphRequest<'a> {
    /// The font file's bytes, and the face's index in it.
    pub font_data: &'a [u8],
    pub face_index: u32,
    pub glyph_id: u32,

    /// The size in physical pixels.
    pub size_px: f32,

    /// How far right of a whole pixel the glyph's origin is (its sub-pixel bin), in physical pixels.
    pub x_offset_px: f32,

    /// The variation asked for (the font's tweak, then the text's own): user-space values.
    pub coords: &'a [(font_types::Tag, f32)],
}

/// Draws an outline glyph: white coverage, its offset from the glyph's origin (on the pixel grid) to its top left, as
/// [`GlyphBitmap`]s are. `None`: drawn as egui draws it.
pub type OutlineGlyphRasterizer = fn(&OutlineGlyphRequest<'_>) -> Option<GlyphBitmap>;

static OUTLINE_GLYPH_RASTERIZER: std::sync::OnceLock<OutlineGlyphRasterizer> = std::sync::OnceLock::new();

/// Every outline glyph from now on drawn by `f` (once: false if one was set already). Glyphs already in the atlas
/// stay as they were drawn.
pub fn set_outline_glyph_rasterizer(f: OutlineGlyphRasterizer) -> bool {
    OUTLINE_GLYPH_RASTERIZER.set(f).is_ok()
}

pub(crate) fn outline_glyph_rasterizer() -> Option<OutlineGlyphRasterizer> {
    OUTLINE_GLYPH_RASTERIZER.get().copied()
}

/// Does this grapheme cluster have emoji presentation, per Unicode (UTS #51)?
///
/// True for clusters that default to a color glyph (😀, 🦀, 🇸🇪, 👨‍👩‍👧),
/// for clusters with an explicit emoji presentation selector (⏮️, U+FE0F),
/// and for emoji modifier (skin tone) sequences (☝🏻).
///
/// False for text-presentation symbols (⏮, ✔, ♥) and for clusters
/// with an explicit text presentation selector (⏮︎, U+FE0E).
///
/// Used by `eframe`'s web glyph rasterizer to guess whether a browser-drawn glyph is color.
pub fn has_emoji_presentation(cluster: &str) -> bool {
    use unicode_properties::emoji::{
        EmojiStatus, UnicodeEmoji as _, is_emoji_presentation_selector,
        is_text_presentation_selector,
    };

    if cluster.is_ascii() {
        return false; // Fast path: no ASCII character has emoji presentation.
    }

    let mut has_emoji_presentation = false;
    for c in cluster.chars() {
        if is_text_presentation_selector(c) {
            return false; // Explicit text presentation wins.
        }
        has_emoji_presentation |= is_emoji_presentation_selector(c)
            || matches!(
                c.emoji_status(),
                EmojiStatus::EmojiPresentation
                    | EmojiStatus::EmojiPresentationAndModifierBase
                    | EmojiStatus::EmojiPresentationAndEmojiComponent
                    | EmojiStatus::EmojiPresentationAndModifierAndEmojiComponent
            );
    }
    has_emoji_presentation
}

#[cfg(test)]
mod has_emoji_presentation_tests {
    use super::has_emoji_presentation;

    #[test]
    fn emoji_presentation() {
        for cluster in [
            "😀",
            "🦀",
            "⏮\u{FE0F}",              // explicit emoji presentation
            "☝🏻",                     // skin tone modifier sequence
            "🇸🇪",                     // flag
            "👨\u{200D}👩\u{200D}👧", // ZWJ sequence
            "1\u{FE0F}\u{20E3}",      // keycap
        ] {
            assert!(has_emoji_presentation(cluster), "{cluster:?}");
        }
    }

    #[test]
    fn text_presentation() {
        for cluster in [
            "",
            "a",
            "1",
            "⏮",
            "⏮\u{FE0E}",  // explicit text presentation
            "😀\u{FE0E}", // explicit text presentation wins
            "✔",
            "♥",
            "©",
            "→",
            "√",
        ] {
            assert!(!has_emoji_presentation(cluster), "{cluster:?}");
        }
    }
}
