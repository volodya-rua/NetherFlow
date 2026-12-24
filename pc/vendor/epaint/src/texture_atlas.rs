use ecolor::Color32;
use emath::{Rect, remap_clamp};

use std::sync::{Arc, Weak};

use crate::{ColorImage, ImageDelta, TextOptions};

// NetherFlow: the graphics card holds the only whole copy of the atlas. Kept here: what's written since the last upload
// (runs of letters side by side in a row), sent as patches; a whole picture only while something asks to read one.
// Without a card to read back from (no `read_card_with` on this thread: tests), the whole picture is kept as before.
type Patches = Vec<([usize; 2], Arc<ColorImage>)>;

type Read = Arc<dyn Fn() -> Option<ColorImage> + Send + Sync>;

std::thread_local! {
    static CARD: std::cell::RefCell<Option<Read>> = const { std::cell::RefCell::new(None) };
}

/// How the atlas's texture is read back from the graphics card — said on the thread that draws (takes the changes);
/// an atlas it takes them from keeps that way of reading, for readers on any thread.
pub fn read_card_with(read: impl Fn() -> Option<ColorImage> + Send + Sync + 'static) {
    CARD.with(|c| *c.borrow_mut() = Some(Arc::new(read)));
}

/// Letters placed side by side since the last upload, in a picture of the atlas's width from their row down.
#[derive(Clone)]
struct Run {
    x0: usize,
    x1: usize,
    y: usize,
    image: ColorImage,
}

/// `from` written into `to` with its top left at `at`; what of it falls outside `to` is left out.
fn blit(to: &mut ColorImage, at: [usize; 2], from: &ColorImage, from_x: usize, w: usize) {
    for y in 0..from.size[1].min(to.size[1].saturating_sub(at[1])) {
        let (a, b) = ((at[1] + y) * to.size[0] + at[0], y * from.size[0] + from_x);
        to.pixels[a..a + w].copy_from_slice(&from.pixels[b..b + w]);
    }
}

fn resized(image: &mut ColorImage, size: [usize; 2]) {
    image.size = size;
    image.source_size = emath::vec2(size[0] as f32, size[1] as f32);
    image.pixels.resize(size[0] * size[1], Color32::TRANSPARENT);
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Rectu {
    /// inclusive
    min_x: usize,

    /// inclusive
    min_y: usize,

    /// exclusive
    max_x: usize,

    /// exclusive
    max_y: usize,
}

#[derive(Copy, Clone, Debug)]
struct PrerasterizedDisc {
    r: f32,
    uv: Rectu,
}

/// A pre-rasterized disc (filled circle), somewhere in the texture atlas.
#[derive(Copy, Clone, Debug)]
pub struct PreparedDisc {
    /// The radius of this disc in texels.
    pub r: f32,

    /// Width in texels.
    pub w: f32,

    /// Where in the texture atlas the disc is.
    /// Normalized in 0-1 range.
    pub uv: Rect,
}

/// Contains font data in an atlas, where each character occupied a small rectangle.
///
/// More characters can be added, possibly expanding the texture.
#[derive(Clone)]
pub struct TextureAtlas {
    size: [usize; 2],

    /// Written since the last upload.
    runs: Vec<Run>,

    /// The whole picture, without the runs still to be sent: only with no card to read, or once a reader asked to keep it.
    whole: Option<ColorImage>,
    keep: bool,

    /// How to read the card's picture back (None: no card — tests —, and the whole picture stays here).
    read: Option<Read>,

    /// The size the card's texture has once all that's sent is on it ([0, 0]: none yet).
    card: [usize; 2],

    /// What's been sent and may not be on the card yet (alive till the painter drops it); true: in a new texture.
    sent: Vec<(Weak<Patches>, bool)>,

    /// Used for when allocating new rectangles.
    cursor: (usize, usize),

    row_height: usize,

    /// Set when someone requested more space than was available.
    overflowed: bool,

    /// pre-rasterized discs of radii `2^i`, where `i` is the index.
    discs: Vec<PrerasterizedDisc>,

    /// Controls how to convert glyph coverage to alpha.
    options: TextOptions,
}

impl TextureAtlas {
    pub fn new(size: [usize; 2], options: TextOptions) -> Self {
        assert!(size[0] >= 1024, "Tiny texture atlas");
        let mut atlas = Self {
            size,
            runs: vec![],
            whole: Some(ColorImage::filled([size[0], 0], Color32::TRANSPARENT)),
            keep: false,
            read: None,
            card: [0, 0],
            sent: vec![],
            cursor: (0, 0),
            row_height: 0,
            overflowed: false,
            discs: vec![], // will be filled in below
            options,
        };

        // Make the top left pixel fully white for `WHITE_UV`, i.e. painting something with solid color:
        let (pos, image) = atlas.allocate((1, 1));
        assert_eq!(
            pos,
            (0, 0),
            "Expected the first allocation to be at (0, 0), but was at {pos:?}"
        );
        image[(0, 0)] = Color32::WHITE;

        // Allocate a series of anti-aliased discs used to render small filled circles:
        // TODO(emilk): these circles can be packed A LOT better.
        // In fact, the whole texture atlas could be packed a lot better.
        // for r in [1, 2, 4, 8, 16, 32, 64] {
        //     let w = 2 * r + 3;
        //     let hw = w as i32 / 2;
        const LARGEST_CIRCLE_RADIUS: f32 = 8.0; // keep small so that the initial texture atlas is small
        for i in 0.. {
            let r = 2.0_f32.powf(i as f32 * 0.5 - 1.0);
            if r > LARGEST_CIRCLE_RADIUS {
                break;
            }
            let hw = (r + 0.5).ceil() as i32;
            let w = (2 * hw + 1) as usize;
            let ((x, y), image) = atlas.allocate((w, w));
            for dx in -hw..=hw {
                for dy in -hw..=hw {
                    let distance_to_center = ((dx * dx + dy * dy) as f32).sqrt();
                    let coverage =
                        remap_clamp(distance_to_center, (r - 0.5)..=(r + 0.5), 1.0..=0.0);
                    image[((x as i32 + hw + dx) as usize, (hw + dy) as usize)] = options
                        .color_transfer_function
                        .color_from_coverage(coverage);
                }
            }
            atlas.discs.push(PrerasterizedDisc {
                r,
                uv: Rectu {
                    min_x: x,
                    min_y: y,
                    max_x: x + w,
                    max_y: y + w,
                },
            });
        }

        atlas
    }

    pub fn options(&self) -> &TextOptions {
        &self.options
    }

    pub fn size(&self) -> [usize; 2] {
        self.size
    }

    /// Returns the locations and sizes of pre-rasterized discs (filled circles) in this atlas.
    pub fn prepared_discs(&self) -> Vec<PreparedDisc> {
        let size = self.size();
        let inv_w = 1.0 / size[0] as f32;
        let inv_h = 1.0 / size[1] as f32;
        self.discs
            .iter()
            .map(|disc| {
                let r = disc.r;
                let Rectu {
                    min_x,
                    min_y,
                    max_x,
                    max_y,
                } = disc.uv;
                let w = max_x - min_x;
                let uv = Rect::from_min_max(
                    emath::pos2(min_x as f32 * inv_w, min_y as f32 * inv_h),
                    emath::pos2(max_x as f32 * inv_w, max_y as f32 * inv_h),
                );
                PreparedDisc { r, w: w as f32, uv }
            })
            .collect()
    }

    fn max_height(&self) -> usize {
        // the initial width is set to the max size
        self.size[1].max(self.size[0])
    }

    /// When this get high, it might be time to clear and start over!
    pub fn fill_ratio(&self) -> f32 {
        if self.overflowed {
            1.0
        } else {
            (self.cursor.1 + self.row_height) as f32 / self.max_height() as f32
        }
    }

    /// The texture options suitable for a font texture
    #[inline]
    pub fn texture_options() -> crate::textures::TextureOptions {
        crate::textures::TextureOptions::LINEAR
    }

    /// The full font atlas image, made for the reader (read back from the card when it isn't kept here).
    pub fn image(&self) -> ColorImage {
        let mut image = self.sent_image();
        resized(&mut image, self.size);
        for r in &self.runs {
            blit(&mut image, [r.x0, r.y], &r.image, r.x0, r.x1 - r.x0);
        }
        image
    }

    /// The full image, kept here from now on while this atlas lasts: for a look that reads its letters as they come.
    pub fn whole(&mut self) -> &ColorImage {
        self.keep = true;
        let mut image = match self.whole.take() {
            Some(image) => image,
            None => self.sent_image(),
        };
        resized(&mut image, self.size);
        for r in &self.runs {
            blit(&mut image, [r.x0, r.y], &r.image, r.x0, r.x1 - r.x0);
        }
        self.whole.insert(image)
    }

    /// Everything sent so far: the kept picture, or the card's with what may not have reached it yet written over.
    fn sent_image(&self) -> ColorImage {
        if let Some(whole) = &self.whole {
            return whole.clone();
        }
        let waiting: Vec<(Arc<Patches>, bool)> = self.sent.iter().filter_map(|(p, new)| Some((p.upgrade()?, *new))).collect();
        let card = if waiting.iter().any(|(_, new)| *new) { None } else { self.read.as_ref().and_then(|read| read()) };
        let mut image = card.filter(|i| i.size[0] == self.size[0]).unwrap_or_else(|| ColorImage::filled([self.size[0], 0], Color32::TRANSPARENT));
        resized(&mut image, self.size);
        for (patches, _) in &waiting {
            for (at, patch) in patches.iter() {
                blit(&mut image, *at, patch, 0, patch.size[0]);
            }
        }
        image
    }

    /// Call to get the change to the image since last call.
    pub fn take_delta(&mut self) -> Option<ImageDelta> {
        if let Some(read) = CARD.with(|c| c.borrow().clone()) {
            self.read = Some(read);
        }
        if !self.keep && !crate::KEEP_WHOLE.load(std::sync::atomic::Ordering::Relaxed) && self.read.is_some() {
            self.whole = None;
        }
        if let Some(whole) = &mut self.whole {
            resized(whole, self.size);
        }
        let mut patches = Patches::new();
        for r in core::mem::take(&mut self.runs) {
            let (w, h) = (r.x1 - r.x0, r.image.size[1]);
            if w == 0 || h == 0 {
                continue;
            }
            let patch = r.image.region_by_pixels([r.x0, 0], [w, h]);
            if let Some(whole) = &mut self.whole {
                blit(whole, [r.x0, r.y], &patch, 0, w);
            }
            patches.push(([r.x0, r.y], Arc::new(patch)));
        }
        let (pos, first) = patches.first().map(|(at, p)| (*at, p.clone()))?;
        let texture = (self.card != self.size).then_some((self.size, self.card != [0, 0]));
        self.card = self.size;
        let patches = Arc::new(patches);
        self.sent.retain(|(p, _)| p.strong_count() > 0);
        self.sent.push((Arc::downgrade(&patches), matches!(texture, Some((_, false)))));
        let mut delta = ImageDelta::partial(pos, first, Self::texture_options());
        delta.texture = texture;
        delta.more = patches;
        Some(delta)
    }

    /// Returns the coordinates of where the rect ended up, and the picture to draw it into: the atlas's width, from the
    /// rect's top row down (so write at `(x + i, j)`).
    pub fn allocate(&mut self, (w, h): (usize, usize)) -> ((usize, usize), &mut ColorImage) {
        /// On some low-precision GPUs (my old iPad) characters get muddled up
        /// if we don't add some empty pixels between the characters.
        /// On modern high-precision GPUs this is not needed.
        const PADDING: usize = 1;

        assert!(
            w <= self.size[0],
            "Tried to allocate a {} wide glyph in a {} wide texture atlas",
            w,
            self.size[0]
        );
        if self.cursor.0 + w > self.size[0] {
            // New row:
            self.cursor.0 = 0;
            self.cursor.1 += self.row_height + PADDING;
            self.row_height = 0;
        }

        self.row_height = self.row_height.max(h);

        let required_height = self.cursor.1 + self.row_height;

        if required_height > self.max_height() {
            // This is a bad place to be - we need to start reusing space :/

            log::warn!("epaint texture atlas overflowed!");

            self.cursor = (0, self.size[1] / 3); // Restart a bit down - the top of the atlas has too many important things in it
            self.overflowed = true; // this will signal the user that we need to recreate the texture atlas next frame.
        } else {
            while required_height >= self.size[1] {
                self.size[1] *= 2; // double the height
            }
        }

        let pos = self.cursor;
        self.cursor.0 += w + PADDING;

        // (overflowed, it writes over old letters: each on its own then, so nothing between them is wiped)
        let joins = !self.overflowed && self.runs.last().is_some_and(|r| r.y == pos.1 && r.x1 + PADDING == pos.0);
        if !joins {
            self.runs.push(Run { x0: pos.0, x1: pos.0, y: pos.1, image: ColorImage::filled([self.size[0], 0], Color32::TRANSPARENT) });
        }
        let run = self.runs.last_mut().expect("just pushed");
        run.x1 = pos.0 + w;
        if h > run.image.size[1] {
            resized(&mut run.image, [self.size[0], h]);
        }

        (pos, &mut run.image)
    }
}
