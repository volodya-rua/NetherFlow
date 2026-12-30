// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
//! Settings: the panel under the header's gear. Every row the app's own Settings has on a computer (index.html's
//! renderTextPanel), in its order and its words, each choice kept under the app's own name for it. A row whose part
//! of the app isn't built yet is drawn dim, marked, and says so when pressed.

use crate::screen::Cx;
use crate::themes::look::{self, B};
use crate::ui::{self, fade, lbl, txt, Fam};
use crate::{gfx, icons, moods, Act, App, Panel};
use eframe::egui::{self, pos2, vec2, Align2, Color32, Pos2, Rect, Sense, Stroke, StrokeKind};
use crate::{pfind, swipe};

/// A row measured: what it gives to press (boxes from its left, its block's top), how tall that block is, its note.
type Laid = (Vec<Rect>, f32, Option<std::sync::Arc<egui::Galley>>);

/// What a row gives to press.
#[derive(Clone, Copy)]
pub enum Kind {
    Seg(&'static [&'static str]),
    Step(i32, i32, &'static str), // (from, to, the unit said after the number)
    Pill(&'static str),
    Slide(i32, i32, i32, &'static str), // (a plain line with a dot: from, to, its step, the unit)
    Ticks(&'static [&'static str]),     // (pick several: the names ticked, " | " between — knobs.rs)
    Order(&'static [&'static str]),     // (every name, in your order)
}

pub struct Row {
    pub label: &'static str,
    pub kind: Kind,
    pub cur: String, // (the choice in force; none where the row's part isn't built)
    pub note: String,
    pub live: bool,
    pub soon: Vec<&'static str>, // (a working row's choices that aren't built yet)
}

pub const SIZES: &[&str] = &["80%", "90%", "100%", "110%", "125%", "150%"];

/// What home shows by the welcome (its row, at the user's word: "add an option where the user can choose what they want
/// on the home screen like both the albums and the songs or only one or none"): the first the default.
pub const HOME_ROWS: &[&str] = &["Albums and songs", "Albums", "Songs", "None"];

/// The themes, as Theme's row has them (presets.rs).
pub(crate) fn theme_names() -> &'static [&'static str] {
    ROWS.iter().find(|r| r.0 == "Theme").map_or(&[], |r| r.1)
}

/// "125%" as 1.25.
pub fn zoom(size: &str) -> f32 {
    size.trim_end_matches('%').parse::<f32>().map_or(1., |v| v / 100.) * phone_test().unwrap_or(1.)
}

// (the tests' NETHERFLOW_PHONE=<pixels a point>: a phone's screen and its graphics rules on the PC — best on a weak built-in
// chip, about a middling phone's: an emulator draws with the PC's best card, and shows none of a real phone's lag)
fn phone_test() -> Option<f32> {
    static K: std::sync::OnceLock<Option<f32>> = std::sync::OnceLock::new();
    *K.get_or_init(|| std::env::var("NETHERFLOW_PHONE").ok()?.parse().ok())
}

/// A phone's graphics chip draws it: the backdrop — soft light on a screen of about three pixels a point — at its
/// quality's own share of the pixels, stretched over the screen (the page's rule for a phone), where a computer's is
/// never fewer than the window's own.
pub fn phone_card() -> bool {
    cfg!(target_os = "android") || phone_test().is_some()
}

/// Whether home has its search (pages.rs, home_search; a phone's: Player.kt, HomeSearch).
pub const SEARCH_HOME: &str = "Search on Home";

/// The rows of Classic (the page's CLASSIC, as a computer has them); Advanced has them all.
const CLASSIC: &[&str] = &["Settings", crate::presets::ROW, crate::knobs::ROW, "Theme", "Update", "Privacy", "Interface size", "Top buttons", look::SHAPE, crate::spread::ROW, crate::intro::ROW, "Daily lines", SEARCH_HOME, "Show", crate::place::ROW, "Volume slider", crate::screen::WORDS, crate::plays::TAG, "Hide controls", PLATES, FROSTED, crate::paused::ROW, crate::paused::SCREEN, "Lyrics animation", "Lyrics size", "Song parts", crate::dbl::ROW, "Autoplay", "Smooth mix", "Sync", "Liked songs offline", "Island", "Your other NetherFlow"];

/// A phone's own rows: there in Classic too.
const PHONE: &[&str] = &["Mic button", "Drive mode", "Folders on the home screen", "Update notifications", "Liked songs offline"];

/// Each row: its name, its choices, its note — the page's own words.
const ROWS: &[(&str, &[&str], &str)] = &[
    ("Settings", &["Classic", "Advanced", YOURS], "Classic: the main ones. Advanced: all of them. Yours: the rows you pinned from a row's menu (a right press on it, or hold it)."),
    (crate::presets::ROW, crate::presets::CHOICES, "Add your own, share or add a settings code."),
    (crate::knobs::ROW, &["Open"], "Every part of the app your way, a page for each."),
    ("Theme", &["NetherFlow", "Stickman", "Spider", "Blocks", "Tactical", "Ops", "Redline", crate::themes::GLASS], "The whole look of the app at once."),
    ("Update", &[], ""),
    ("Update notifications", &["On", "Off"], "Says when a new version is out. Checked daily."),
    ("Privacy", &["Count me once"], "Not counted. Count me once adds 1 to the public install count, nothing about you."),
    ("Interface size", SIZES, "Makes everything larger or smaller."),
    ("Top buttons", &["Icons", "Names"], "Top buttons as icons, or names where there's room."),
    (look::SHAPE, look::SHAPES, "Capsule: round ends. Box: smooth, rounded corners. Some themes keep their own."),
    (crate::spread::ROW, crate::spread::LOOKS, "Classic: the usual ones. Experimental: new ones, each a full page (not in small windows)."),
    (crate::intro::ROW, &["On", "Off"], "The logo's film as the app opens. Off: straight to home."),
    ("Home", HOME_ROWS, "Home shows albums, recent songs, both or none."),
    ("Daily lines", &["On", "Off"], "Two big lines on home, new each part of the day."),
    (SEARCH_HOME, &["On", "Off"], "The search on home: the magnifier and its line."),
    ("Show", &["Lyrics", "Cover", "Visualiser"], "What the player shows. Tap the cover, or press V, to switch."),
    (crate::place::ROW, crate::place::CHOICES, "Design: drag, size or hide each part yourself."),
    ("Hide controls", &["Off", "Full screen", "On"], "Controls fade while a song plays. Full screen: only there."),
    (PLATES, &["Off", "On"], "A frosted panel behind the buttons and the icons. Until you pick: on with Glass or ASCII backgrounds."),
    (FROSTED, &["Off", "On"], "Settings, the mood menu and every other panel and menu frosted the same way."),
    (crate::paused::ROW, crate::paused::MOVES, "Pause: the background and lyrics stop too."),
    (crate::paused::SCREEN, crate::paused::THINGS, "What the song page shows while paused."),
    ("Lyrics animation", &["Classic", "NFF", "Scroll", "Lens", "Pop", "Drift", "Wall", "Wave", "Spiral", "Shatter", "Fireworks", "Swarm", "Black Hole", "Cylinder", "Globe", "Helix", "DNA", "Tornado", "Ribbon", "Orbit", "Atom", "Tunnel", "Cube", "Echo", "Smear", "Glitch", "Stretch"], "How the lyrics move. NFF: light pours from each word."),
    ("Lyrics font", &["Poster", "Vogue", "Neon", "Arcade", "Vinyl", "Glitch", "Graffiti", "Cyber", "Wide", "Stencil", "Bubble", "Melt", "Gothic", "Voxel", "Hype", "Glaze", "Foil", "Groove", "Epic", "Disco", "Deco", "Haunt", "Rodeo", "Waltz", "Brush", "Bounce", "Varsity", "Marquee", "Gummy", "Boom", "Letter", "Laser", crate::sysfonts::CHIP], "The typefaces for the lyrics."),
    (crate::fonts::EMOJI_ROW, &[], "The app's emoji, or an emoji font of your own."),
    ("Beat style", &["Wave", "Silk", "Aura", "Petals", "Liquid", "Nova", "Vortex", "Flame", "Classic"], "The ring round the record, in the Cover view."),
    ("Beat on the screen edges", &["Off", "On"], "The beat along the edges of the screen too."),
    ("Timeline", crate::timeline::BARS, "The bar that shows where the song is."),
    ("Volume slider", &["Classic", "Ruler"], "Ruler: ticks that slide under a needle. Classic: a line with a dot."),
    (crate::screen::WORDS, &["On", "Off"], "The line of words turning round it. Off: just the button."),
    (crate::plays::TAG, &["On", "Off"], "On the player: where the song plays from, and its quality."),
    ("Lyrics size", &["Extra small", "Small", "Normal", "Large"], "How big the lyrics are. Long lines shrink to fit."),
    ("Lyrics alignment", &["Left", "Center", "Right"], ""),
    ("Song parts", &["Full", "No dots", "Lines only", "Off"], "Verses and choruses beside the lyrics, a dot for each line."),
    ("Romanize lyrics", &["Off", "On"], "Hindi, Korean and other scripts in Latin letters."),
    ("Lyrics overlay", &["Off", "On"], "The sung line, faint, over your other apps."),
    ("Overlay place", &["Top", "Middle", "Bottom", "Move it"], "Where the overlay sits. Move it: drag it anywhere."),
    ("Overlay see-through", &["0%", "10%", "20%", "30%", "40%", "50%", "60%", "70%", "80%"], "How see-through the overlay's words are."),
    ("Overlay size", &["Small", "Normal", "Large"], "How big the overlay's words are."),
    ("Overlay animation", &[crate::overlay::SAME, "Classic", "Scroll", "Pop", "Smear", "Glitch"], "How its line comes and goes. Same as the app: your lyrics animation, where it can."),
    ("Overlay font", &[crate::overlay::SAME_FONT], "The overlay's typeface. Your own fonts too."),
    ("Overlay next line", &["On", "Off"], "The line after it, fainter, under it."),
    ("Overlay backing", &["Off", "Soft"], "A soft dark panel behind it, for busy screens."),
    ("Overlay colour", &["Mood", "White"], "Mood: lightly tinted by the mood. White: plain white."),
    ("Skip back / forward", &[], "For the ⟲ ⟳ buttons and the ← → keys."),
    (crate::dbl::ROW, &["Off", "On"], "A double-click (or a double-tap) on open space pauses or plays."),
    ("Autoplay", &["On", "Off"], "When the list ends, similar songs play on."),
    ("Open the player when a song starts", &["On", "Off"], "Off: the song plays and you stay where you are."),
    ("Instant start", &["On", "Off"], "Your last 100 songs start at once. About 25 MB."),
    ("Kept song starts", &["Clear"], "Deletes them now (they're kept again as you play)."),
    ("AI karaoke", &["Get"], "For Sing: AI takes the singer out, on this device."),
    ("Voice pack", &["Get"], "Voice control that hears you better, on this device only. From Hugging Face."),
    ("Mic button", &["Off", "On"], "Shows the mic at the top for voice search."),
    ("Hey NetherFlow", &["Off", "On"], "Say \"Hey NetherFlow, next song\". The mic listens while the app is open. Nothing is kept or sent."),
    ("Lyrics timing", &["Get"], "Times lyrics that have no timing, on this device. From Hugging Face."),
    ("Smooth mix", &["Off", "On"], "Songs blend like a DJ mix, on the beat."),
    ("Sync", &["Set up"], "Your likes, playlists, albums, history and stats on all your devices. No account."),
    ("Download music videos", &["Off", "On"], "Downloads keep their music video, for Extreme lyrics offline. Tens of MB each."),
    ("Liked songs offline", &["Off", "On"], "Liked songs save by themselves, to play offline."),
    ("Imported playlists", &["Kept in sync", "As imported"], "Kept in sync: checked daily for new songs (its source sees your IP)."),
    ("Your other NetherFlow", &["Bring over"], "Its likes, playlists and settings, brought here. Nothing is lost."),
    ("Folders on the home screen", &["Off", "On"], "Liked songs, downloads and playlists on home."),
    ("Discord status", &["Off", "On"], "Shows your song on your Discord status. People who see it can ask to listen along."),
    ("Listen together requests", &["On", "Off"], "Anyone who can see your Discord status can ask to listen along. You choose."),
    ("Island", &["On", "Off"], "The song playing, in a small island over other apps."),
    ("Island look", &["Floating", "Edge"], "Floating: a pill you put anywhere. Edge: melts into a screen edge."),
    ("Island glow", &["On", "Off"], "A soft glow round the island, with the bass."),
    ("Island size", &["Small", "Normal", "Large"], "How big the island is."),
    ("Island beat", &["Bars", "Wave", "Dots", "Off"], "How the island shows the beat."),
    ("Island cover", &["Rounded", "Round", "Spinning"], "The island's cover. Spinning turns like a record."),
    ("Island background", &["Black", "Colour", "Picture", "Video", "Background"], "What fills the island behind its words."),
    ("Island scene", crate::island::SCENES, "The island's background. As the app: the app's own."),
    ("Island colour", &["Pick"], "Pick the island's colour."),
    ("Island picture", &["Choose", "Gallery", "Edit"], "Choose your own, get one from the Gallery, or move and zoom it."),
    ("Island video", &["Choose", "Gallery", "Edit"], "Choose your own, get one from the Gallery, or move and zoom it."),
    ("Island brightness", &["20%", "40%", "60%", "80%", "100%"], "Lower: the island's words stand out more."),
    ("Island position", &["Move it", "Top middle"], "Drag the island anywhere. Ctrl+Alt+I moves it from any app."),
    ("Hold to move", &[], "How long to hold the island before it moves."),
    ("Cursor", &["Glow", "System"], "Glow: a glowing arrow. System: your own. Themes keep theirs."),
    ("Drive mode", &["Start"], "Big, simple controls for the road. Swipe to change songs."),
    ("Keyboard focus", &["Off", "On"], "Tab moves between buttons and shows where you are."),
];

/// The Visualiser's own row (under Show, while that is what's shown): Auto, or one of its looks.
const VIS: &[&str] = &["Auto", "Fold", "Mirror", "Ether", "Spiral", "Portal", "Lace", "Veil", "Nova"];

/// The Visualiser's row as kept: a look of the row, else the default (Ether: a look taken out, saved earlier, shows it).
fn vis_kept(v: &str) -> &'static str {
    VIS.iter().copied().find(|l| *l == v).unwrap_or("Ether")
}

/// The Cover background's own row: the lyrics over its cover, or the cover by itself.
pub const COVER_LYRICS: &str = "Lyrics over the cover";
/// The ones shown clean, with no grain over them (the user's word): plain ones, and every picture-like one.
pub(crate) const CLEAN: &[&str] = &["Gradient", crate::extreme::mv::OWN, "GoFlow", "Soul Lyrics", "Soul", "Liquid", "Lava", "Bloom", "Aurora", "Prism", "Glass Tiles", "Tunnel", "Deep Field", "Tide", "Coral", "Mandala", "Black Hole", "Galaxy", "Nebula", "Satin", "Julia", "ASCII Koi", "ASCII Hands", "LED Stars", "Halftone", crate::wall::NAME];

/// The background with none picked.
pub(crate) const BACKGROUND: &str = "Tide";

/// A background by its name as kept (Glass Tiles was Afterimage; Afterglow Nobody, Beams Crossfade, Satin Mesh and
/// Carving Crystal until 19 Dec: the user's "make their names to suit them"; Soul Soul II until 22 Dec, at their word); one taken out since: none.
pub(crate) fn bg_named(v: &str) -> Option<&'static str> {
    let v = match v {
        "Afterimage" => "Glass Tiles",
        "Nobody" => "Afterglow",
        "Crossfade" => "Beams",
        "Mesh" => "Satin",
        "Crystal" => "Carving",
        "Soul II" => "Soul",
        "Storm" | "Vortex" | "Hyperbolic" | "Fireflies" => "Smoke", // (taken out at the user's word, 22 Dec)
        "Rise" | "Horizon" => "Smoke", // (taken out at the user's word, 23 Dec; the Rise mood stays)
        v => v,
    };
    BACKGROUNDS.iter().copied().find(|b| *b == v)
}

/// The backgrounds, as the mood menu lists them (the page's THEMES less the themes' own scenes).
pub(crate) const BACKGROUNDS: &[&str] = &["Smoke", "Afterglow", "Tide", "Glyph", "Beams", "Flare", "Glass Tiles", "GoFlow", "Soul", "Folds", "Aurora", "Liquid", "Lava", "Rings", "Nebula", "Prism", "Silk", "Satin", "Black Hole", "Tunnel", "Kaleido", "Gyroid", "Mandala", "Fractal", "Julia", "Carving", "Cosmos", "Galaxy", "Ribbons", "Synapse", "Bloom", "Coral", "Deep Field", "Ridges", "Rosette", "ASCII Koi", "ASCII Hands", "Pictures", "Gradient", "Cover", SIDE, crate::wall::NAME, "LED Stars", "Halftone"];
/// The frosted panel behind the controls under the timeline and the icons at the top (plates): Settings › Controls alone
/// (the user's word, 22 Dec: "i want it in the settings").
pub(crate) const PLATES: &str = "Frosted background";
/// The same frost on every panel and menu the app draws its own of (the user's word, 22 Dec: "add one more setting below
/// that for making the panels of the settings, moods and all the others also to be looking the same"): right under
/// Frosted background; a phone's too, real frost under its own panels (Frost.kt).
pub(crate) const FROSTED: &str = "Frosted panels";
/// Side by side (the user's word, 19 Dec: "the music cover should be on the left and on the right the music lyrics like
/// 50/50"): the Cover background with its cover in the middle of the left half, the lyrics in the right half.
pub(crate) const SIDE: &str = "Side by side";

/// The Background quality's steps (the page's BGQ): the share of the window's real pixels drawn (a point of the screen
/// counted as `dpr` pixels at most) and the most of them in all, the noise's detail, the extra layers (0 smoke · 1 + silk
/// threads · 2 + moving light and dust · 3 deeper fractals), drawn every Nth frame, the grain, one still picture.
/// (A background is never drawn at fewer pixels than the window's own, whatever the share: gfx.rs — only the Visualiser's
/// share goes under it.)
pub struct Bgq {
    pub name: &'static str,
    pub res: f32,
    pub max_px: f32,
    pub oct: f32,
    pub fx: f32,
    pub every: u32,
    pub grain: f32,
    pub still: bool,
    pub dpr: f32,
}
#[allow(clippy::too_many_arguments)]
const fn bgq(name: &'static str, res: f32, max_px: f32, oct: f32, fx: f32, every: u32, grain: f32, still: bool, dpr: f32) -> Bgq {
    Bgq { name, res, max_px, oct, fx, every, grain, still, dpr }
}
pub static BGQ: [Bgq; 7] = [
    bgq("Extreme+", 2., 3.4e7, 7., 3., 1, 0.04, false, f32::INFINITY),
    bgq("Extreme", 2., 3.4e7, 7., 3., 1, 0.04, false, f32::INFINITY),
    bgq("Ultra", 2., 8.3e6, 7., 3., 1, 0.04, false, f32::INFINITY),
    bgq("High", 1., 4.2e6, 6., 2., 1, 0.05, false, 2.),
    bgq("Balanced", 0.6, 1.6e6, 5., 1., 1, 0.06, false, 1.5),
    bgq("Low", 0.4, 0.6e6, 4., 0., 2, 0.07, false, 1.25),
    bgq("Off", 1., 4.2e6, 6., 2., 1, 0.045, true, 1.5), // (one sharp still picture, drawn again only as the colours change)
];
/// How many pixels a point of a phone's screen `bg` is worked out at, at quality `q`, then stretched over it: as few as
/// look the same as the screen's own — measured, gfx.rs's small_is_as_good —, more where stars, lines or edges are in it;
/// one with words, a cover or your own picture in it as sharp as the screen. A phone's screen holds about three pixels a
/// point, more than soft light needs: every one of them worked out was what a phone's graphics spent their time on.
pub fn phone_px(bg: &str, q: &Bgq) -> f32 {
    let own = PHONE_PX.iter().find(|p| p.1.contains(&bg)).map_or(1.5, |p| p.0);
    match q.name {
        _ if own.is_infinite() => own,
        "Extreme+" | "Extreme" | "Ultra" => own.max(2.),
        "Balanced" => own.min(0.9),
        "Low" => own.min(0.6),
        _ => own,
    }
}
const PHONE_PX: &[(f32, &[&str])] = &[
    (f32::INFINITY, &["Cover", SIDE, "Pictures", crate::wall::NAME, "GoFlow", "ASCII Hands", "ASCII Koi", "LED Stars", "Halftone"]), // (LED Stars: its round lights crisp, as in the user's picture — at fewer pixels they blur into a mesh; Halftone: its dots as fine as the screen)
    (0.9, &["Smoke", "Afterglow", "Tide", "Beams", "Folds", "Gyroid", "Kaleido", "Rings", "Silk", "Gradient", "Soul Lyrics", "Ribbons", "Synapse", "Blocks"]), // (soft light: over 45 dB)
    (2., &["Spider", "Stickman", "Redline", "Tactical", "Tunnel", "Deep Field", "Ridges", "Rosette", "Black Hole", "Bloom", "Coral", "Mandala", "Prism", "Lava", "Julia", "Liquid", "Fractal", "Carving", "Flare", "Glyph"]), // (fine lines, hard edges)
];
const BGQ_NAMES: &[&str] = &["Extreme+", "Extreme", "Ultra", "High", "Balanced", "Low", "Off"];

/// The Background quality row's choices: its steps looked the same (measured 13 Dec at 1920 × 1080: Extreme+, Extreme
/// and Ultra the very same picture, High a hair from them — what the lower steps change is only what a slower card
/// needs to keep its frames smooth), so the row is On — the app picks the most this device draws smoothly by itself,
/// from its sharpest down as frames come too slowly — or Off, the background standing still. A quality kept from before
/// is On at that quality (Off, Off); the steps' names stay the tests' (set:Background quality=Balanced).
const BGQ_ROW: &[&str] = &["On", "Off"];

/// Too slow for a quality (the page's stepDown): under 40 frames a second a step down, down to Low and no further: the
/// app never stills the background by itself, only the user's own Off does. Only the app's own pick is ever stepped down,
/// from the sharpest (one's own pick is never changed).
pub fn step_down(q: &str, fps: f32) -> Option<&'static str> {
    if phone_card() {
        return None; // (by what a picture costs it: phone_cost)
    }
    match q {
        "Extreme+" | "Extreme" if fps < 40. => Some("High"), // (Ultra: the same picture as these at 1920 × 1080, and the same cost)
        "Ultra" if fps < 40. => Some("High"),
        "High" if fps < 40. => Some("Balanced"),
        "Balanced" if fps < 40. => Some("Low"),
        _ => None,
    }
}

/// Too much for the graphics built into the processor, by what a moving backdrop's frame costs it (ms of the card's time,
/// the whole frame): over 11 a step down — room left at 60 a second for the rest of the frame and of the PC; from Low,
/// over 20, to one still picture.
pub fn step_down_card(q: &str, ms: f32) -> Option<&'static str> {
    match q {
        "Extreme+" | "Extreme" | "Ultra" if ms > 11. => Some("High"),
        "High" if ms > 11. => Some("Balanced"),
        "Balanced" if ms > 11. => Some("Low"),
        _ => None,
    }
}

// (a modest computer starts at Low. ponytail: by its cores alone — the page also counts 4 GB of memory or less; add
// that with a memory reading)
fn modest() -> bool {
    static M: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *M.get_or_init(|| std::thread::available_parallelism().is_ok_and(|n| n.get() <= 4))
}

/// Back atop a panel (the page's .panel-back, a .link: its arrow and word in the mood's colour, the link's line under it
/// a third of its width, all of it under the pointer — .5 s, cubic-bezier(.7, 0, .2, 1)); `at` its top left, seen within
/// `clip` (scrolled out of it, Tab still reaches it: its panel brings it into view). Whether it was pressed.
#[allow(clippy::too_many_arguments)]
pub(crate) fn back(ui: &mut egui::Ui, p: &egui::Painter, th: &ui::Th, icons: &mut icons::Icons, id: &str, at: Pos2, clip: Rect, name: &str) -> bool {
    let a = th.a;
    let t = lbl("Back", a);
    let h = back_h();
    let r = Rect::from_min_size(at, vec2(28. + t.css_width(p), h)); // (its padding 4 8 8 2, the arrow 14 and a gap of 4)
    let hr = ui::hit(ui, id, r.intersect(clip), name);
    let k = crate::screen::css(ui.ctx(), egui::Id::unique((id, "u")), hr.hovered() || hr.has_focus(), 0.5, (0.7, 0., 0.2, 1.)); // (back on the same curve, as a browser turns it)
    icons.paint(p, &icons::BACK, pos2(at.x + 9., at.y + 4. + 0.5 * (h - 12.)), 14., a);
    t.line(p, pos2(at.x + 20., at.y + 4.), 16.8);
    p.hline(at.x..=at.x + r.width() * (0.3 + 0.7 * k), at.y + h - 1.5, Stroke::new(1., a));
    hr.clicked()
}

/// How wide Back is (its arrow, its word and the padding).
pub(crate) fn back_w(p: &egui::Painter) -> f32 {
    28. + lbl("Back", Color32::WHITE).css_width(p)
}

/// How tall Back is: 12 round its line (16.8 for the app's size; a theme's its own).
pub(crate) fn back_h() -> f32 {
    12. + lbl("Back", Color32::WHITE).lh_for(16.8)
}

/// How far a panel has come in (the page's show: .25 s from see-through, CSS's ease), counted from the first frame it's
/// drawn in after one it wasn't; `id` the panel's own.
pub(crate) fn shown(ctx: &egui::Context, id: &str, t: f64) -> f32 {
    if !crate::cursor::motion() {
        return 1.;
    }
    let k = shown_k(ctx, id, t);
    LEAST.fetch_min(k.to_bits(), std::sync::atomic::Ordering::Relaxed); // (0…1: its bits in the same order)
    k
}

// (the least a panel has been in on a frame it was drawn: the tests' log — 1 with less motion, never faded in)
static LEAST: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0x3f80_0000);
pub(crate) fn least_shown() -> f32 {
    f32::from_bits(LEAST.load(std::sync::atomic::Ordering::Relaxed))
}

/// Since when what `id` names is drawn: from the first frame after one it wasn't — opened again while it still closed
/// (smooth.rs: under .4 s), as before: it comes back as it was, not in from nothing once more.
pub(crate) fn since(ctx: &egui::Context, id: impl std::hash::Hash + std::fmt::Debug, t: f64) -> f64 {
    let nr = ctx.cumulative_frame_nr();
    ctx.data_mut(|d| {
        let e = d.get_temp_mut_or_insert_with(egui::Id::unique(("since", id)), || (nr, t, t));
        if e.0 + 1 < nr && t - e.2 > 0.4 {
            e.1 = t;
        }
        (e.0, e.2) = (nr, t);
        e.1
    })
}

fn shown_k(ctx: &egui::Context, id: &str, t: f64) -> f32 {
    let k = ((t - since(ctx, id, t)) / 0.25).clamp(0., 1.) as f32;
    if k < 1. {
        ctx.request_repaint();
    }
    crate::island::bez(crate::island::EASE, k)
}

/// A panel's thin scroll bar (the page's ::-webkit-scrollbar: 10 wide inside its border, a 4 px thumb in the mood's colour
/// at 45 %, whole under the pointer, 14 clear of each end): `content` how tall all of it is, `scroll` how far down.
pub(crate) fn bar(ui: &egui::Ui, p: &egui::Painter, th: &ui::Th, panel: Rect, content: f32, scroll: &mut f32) {
    let (view, most) = (panel.shrink(1.), (content - panel.height() + 2.).max(0.));
    if most <= 0. {
        return;
    }
    let track = view.height() - 28.;
    let len = (track * view.height() / content).max(24.);
    let strip = Rect::from_min_max(pos2(panel.right() - 11., view.top() + 14.), pos2(panel.right() - 1., view.bottom() - 14.));
    let held = bar_drag(ui, egui::Id::unique("panel-bar"), strip, track - len, len, most, scroll);
    let r = Rect::from_min_size(pos2(panel.right() - 8., view.top() + 14. + (track - len) * *scroll / most), vec2(4., len));
    let over = held || ui.ctx().input(|i| i.pointer.hover_pos()).is_some_and(|at| r.expand2(vec2(3., 0.)).contains(at));
    p.rect_filled(r, 2., fade(th.a, if over { 1. } else { 0.45 }));
}

/// A scroll bar's presses (a panel's, above, and a page's list's: pages.rs): its thumb (`len` tall, `room` to travel
/// down `strip`) dragged, the list following; pressed on the track, the thumb's middle goes there (eased, 0.2 s, even
/// if let go sooner) and can be dragged on from there. True while it's held.
pub(crate) fn bar_drag(ui: &egui::Ui, id: egui::Id, strip: Rect, room: f32, len: f32, most: f32, scroll: &mut f32) -> bool {
    type Grab = (f32, f32, f64, f32); // (how far down the thumb it's held, the scroll at the press, when — below 0: on the thumb, no ease —, the scroll wanted)
    let r = ui.interact(strip, id, Sense::click_and_drag());
    let (ctx, gid) = (ui.ctx(), id.with("grab"));
    let (now, held) = (ctx.input(|i| i.time), r.is_pointer_button_down_on());
    let was = ctx.data(|d| d.get_temp::<Grab>(gid));
    let g = match (held, r.interact_pointer_pos(), was) {
        (true, Some(at), was) => {
            let thumb = strip.top() + room * *scroll / most;
            let (grab, from, t0) = was.map(|g| (g.0, g.1, g.2)).unwrap_or_else(|| if (thumb..thumb + len).contains(&at.y) { (at.y - thumb, *scroll, -1.) } else { (len / 2., *scroll, now) });
            Some((grab, from, t0, ((at.y - grab - strip.top()) / room.max(1.) * most).clamp(0., most)))
        }
        (false, _, Some(g)) if g.2 >= 0. && now - g.2 < 0.2 => Some(g), // (let go before it got there: it goes on)
        (false, _, Some(g)) => {
            *scroll = g.3;
            None
        }
        _ => None,
    };
    match g {
        Some(g) => {
            ctx.data_mut(|d| d.insert_temp(gid, g));
            let k = if g.2 < 0. { 1. } else { ((now - g.2) / 0.2).clamp(0., 1.) as f32 };
            if k < 1. {
                ctx.request_repaint();
            }
            *scroll = g.1 + (g.3 - g.1) * crate::island::bez(crate::island::EASE, k);
        }
        None => {
            ctx.data_mut(|d| d.remove::<Grab>(gid));
        }
    }
    held
}

/// The scroll bars' readings in the tests' log: a panel's (Settings, People, Sync) and a page's list's.
pub fn bars_log(a: &App) -> Vec<String> {
    vec![format!("   bars | scroll {:.0} | page scroll {:.0}", a.scroll, a.page_scroll)]
}

/// A row's name as the table has it (the tests' --do set:Name=Choice).
pub fn label(name: &str) -> Option<&'static str> {
    if let Some(l) = crate::extreme::LABELS.iter().find(|l| **l == name) {
        return Some(l); // (Extreme lyrics' rows, after Background quality: extreme.rs)
    }
    if let Some(l) = crate::edges::LABELS.iter().find(|l| **l == name) {
        return Some(l); // (the edges' rows that show after a choice: edges.rs)
    }
    if name == crate::eq::TUNE {
        return Some(crate::eq::TUNE); // (the Audio profile's sliders: eq.rs)
    }
    if name == crate::tiles::ROW {
        return Some(crate::tiles::ROW); // (tiles.rs)
    }
    ROWS.iter().map(|r| r.0).chain(["Visualiser", "Mood", "Background", "Background quality", "Background beat", COVER_LYRICS, crate::paused::YOURS, "Your colours", crate::word::ROW, crate::extreme::mv::LINK, crate::gallery::ROW, HIDE, PIN, SHOW, REORDER]).find(|l| *l == name).or_else(|| crate::knobs::find(name).map(|k| k.label)).or_else(|| crate::knobs::own(name)) // (Customize's choices, and its own rows: knobs.rs)
}

// a slider row's line, this far in from each end of its box: its dot drawn on it, a press read on it — a press right on
// the dot keeps its value (the checker's "a click on the dot moves the slider a step", 23 Dec)
const SLIDE_IN: f32 = 7.;

// where a slider's dot is on its line (its box `b`), `k` of the way along
fn slide_x(b: Rect, k: f32) -> f32 {
    b.left() + SLIDE_IN + (b.width() - 2. * SLIDE_IN) * k
}

// … and its value pressed or dragged to `x`, on its steps
fn slide_at(b: Rect, x: f32, from: i32, to: i32, step: i32) -> i32 {
    from + (((x - b.left() - SLIDE_IN) / (b.width() - 2. * SLIDE_IN)).clamp(0., 1.) * (to - from) as f32 / step as f32).round() as i32 * step
}

/// A mood's swatch: its three colours in a ball lit from the upper left (the page's radial-gradient at 30 % 30 %: the
/// first colour there, the second 62 % of the way to the farthest corner, the page's colour at it).
fn swatch(p: &egui::Painter, c: Pos2, r: f32, a: Color32, b: Color32, bg: Color32) {
    let g = vec2(-0.4 * r, -0.4 * r);
    let far = 1.4 * r * std::f32::consts::SQRT_2;
    let col = |d: f32| {
        let t = d / far;
        if t < 0.62 { ui::mix(a, b, t / 0.62) } else { ui::mix(b, bg, ((t - 0.62) / 0.38).min(1.)) }
    };
    const N: u32 = 28;
    let mut m = egui::Mesh::default();
    m.colored_vertex(c + g, a);
    // (three rings out to the ball's edge, then a soft last pixel)
    for ring in 1..=4u32 {
        for i in 0..N {
            let u = egui::Vec2::angled(i as f32 / N as f32 * std::f32::consts::TAU);
            let gu = g.dot(u);
            let edge = -gu + (gu * gu - (g.length_sq() - r * r)).sqrt();
            let d = if ring == 4 { edge + 1. } else { edge * ring as f32 / 3. };
            m.colored_vertex(c + g + u * d, if ring == 4 { Color32::TRANSPARENT } else { col(d) });
        }
    }
    for i in 0..N {
        m.add_triangle(0, 1 + i, 1 + (i + 1) % N);
    }
    for ring in 0..3 {
        for i in 0..N {
            let (o, q, j) = (1 + ring * N, 1 + (ring + 1) * N, (i + 1) % N);
            m.add_triangle(o + i, q + i, q + j);
            m.add_triangle(o + i, q + j, o + j);
        }
    }
    p.add(egui::Shape::mesh(m));
}

impl App {
    /// The interface's size, as kept ("100%" when none is).
    pub fn ui_size(&self) -> &'static str {
        if crate::phone::on() {
            return "100%"; // (Android has its own size for every app: one kept from before would only move the picture off its screens)
        }
        let v = self.store.get("netherflow.uisize");
        SIZES.iter().copied().find(|s| *s == v).unwrap_or("100%")
    }

    /// How many seconds the skip buttons and the ← → keys go (1 to 60; 10 when none is kept).
    pub fn jump(&self) -> i32 {
        self.store.get("netherflow.jump").parse::<f64>().map_or(10, |n| n.round().clamp(1., 60.) as i32)
    }

    pub fn home_searching(&self) -> bool {
        self.store.get("netherflow.homesearch") != "Off"
    }

    /// What home shows by the welcome, as kept (HOME_ROWS; when none is, "Albums and songs" — on a phone "Songs", the
    /// user's word, 23 Dec: "albums = off (only for mobile)"). Each pick is kept by its name, so this never turns one.
    pub fn home_rows(&self) -> &'static str {
        let v = self.store.get("netherflow.homerows");
        HOME_ROWS.iter().copied().find(|s| *s == v).unwrap_or(if crate::phone::on() { HOME_ROWS[2] } else { HOME_ROWS[0] })
    }

    /// Settings › Top buttons: the header's tools by their names, not their icons (the user's "add an option which will
    /// show names instead of logos for these buttons"; Icons when none is kept) — screen.rs.
    pub fn top_names(&self) -> bool {
        self.store.get("netherflow.topbtns") == "Names"
    }

    /// What Settings' search looks through: every row, Classic or Advanced, and the mood menu's (its Background and
    /// Extreme lyrics), each once. A row found and pressed is set as it is anywhere (Act::Set).
    /// The mood menu's Mood and Theme come too, as rows (pressing a choice sets it, as its chip or card does), the
    /// Settings row says the mode in force, and a theme's own scene is among Background's choices. Customize's new
    /// choices shown now come last (knobs.rs).
    pub fn search_rows(&self) -> Vec<Row> {
        let mut out = self.setting_rows_in(true);
        if let Some(r) = out.iter_mut().find(|r| r.label == "Settings") {
            r.cur = self.set_mode().into(); // (Yours too: knobs/setpanel.rs)
        }
        let theme = ROWS.iter().find(|r| r.0 == "Theme").map(|&(label, names, note)| Row { label, kind: Kind::Seg(names), cur: self.theme_name().into(), note: note.into(), live: true, soon: vec![] });
        let mood = Row { label: "Mood", kind: Kind::Seg(mood_names()), cur: self.mood_pref().into(), note: "The app's colours: Auto takes each song's from its cover.".into(), live: true, soon: vec![] };
        for r in theme.into_iter().chain([mood]).chain(self.extreme_rows(self.themes_rows(self.mood_rows(), true), "Background quality")).chain(self.knob_rows(crate::knobs::Door::Customize)) {
            if !out.iter().any(|x| x.label == r.label) {
                out.push(r);
            }
        }
        out
    }

    /// A row found by Settings' search opened (Enter, or its name pressed): the words cleared and the row lit where it
    /// is — on Settings as it stands (Customize's, found there), else in Customize (its new choices), else in the mood
    /// menu (Mood, Theme, Background, Extreme lyrics in Classic …), else in Advanced, which Settings is put in.
    pub(crate) fn open_found(&self, ctx: &egui::Context, acts: &mut Vec<Act>, label: &'static str) {
        pfind::jump(ctx, "settings", label);
        // (one you hid, or on a page you hid: shown again — knobs/setpanel.rs)
        let back = self.setpanel_back(label);
        let here = !back.is_empty() && self.set_mode() != YOURS && self.setting_rows_in(self.set_mode() == "Advanced").iter().any(|r| r.label == label);
        acts.extend(back.into_iter().map(|v| Act::Set(SHOW, v)));
        if self.custom || here || self.setting_rows().iter().any(|r| r.label == label) {
            return;
        }
        if crate::knobs::tag(label).is_some() {
            acts.push(Act::Set(crate::knobs::ROW, "Open".into())); // (its page glided to as it opens: the jump's)
        } else if ["Mood", "Theme"].contains(&label) || self.extreme_rows(self.mood_rows(), "Background quality").iter().any(|r| r.label == label) {
            acts.push(Act::Panel(Panel::Moods));
            pfind::jump(ctx, "moods", match label { "Mood" => "Moods", "Theme" => "Themes", l => l });
        } else {
            acts.push(Act::Set("Settings", "Advanced".into()));
        }
    }

    pub fn setting_rows(&self) -> Vec<Row> {
        self.setpanel_rows() // (Classic's or Advanced's, your hidden ones out, your pinned ones in; or Yours: knobs/setpanel.rs)
    }

    /// Settings' rows as Classic (`adv` false) or Advanced shows them, whichever is picked (presets.rs reads every row).
    pub fn setting_rows_in(&self, adv: bool) -> Vec<Row> {
        let rows = ROWS.iter().filter(|r| adv || CLASSIC.contains(&r.0) || PHONE.contains(&r.0) && crate::phone::on());
        let mut out: Vec<Row> = rows.map(|&(label, names, note)| {
            let (cur, live) = match label {
                "Settings" => (if adv { "Advanced" } else { "Classic" }.to_string(), true),
                crate::presets::ROW => (String::new(), true), // (three buttons, each opening its panel: presets.rs)
                crate::knobs::ROW => (String::new(), true), // (opens Customize: knobs.rs)
                "Theme" => (self.theme_name().to_string(), true), // (themes.rs)
                "Interface size" => (self.ui_size().to_string(), true),
                "Home" => (self.home_rows().to_string(), true),
                "Top buttons" => (if self.top_names() { "Names" } else { "Icons" }.to_string(), true),
                crate::intro::ROW => (if self.store.get(crate::intro::KEY) == "Off" { "Off" } else { "On" }.to_string(), true),
                "Daily lines" => (if self.store.get("netherflow.dailylines") == "Off" { "Off" } else { "On" }.to_string(), true),
                SEARCH_HOME => (if self.home_searching() { "On" } else { "Off" }.to_string(), true),
                "Open the player when a song starts" => (if self.open_player() { "On" } else { "Off" }.to_string(), true),
                "Skip back / forward" => (self.jump().to_string(), true),
                "Folders on the home screen" => (if self.folders { "On" } else { "Off" }.to_string(), true),
                "Show" => (self.view().to_string(), true),
                "Beat style" => (self.beat().to_string(), true),
                "Timeline" => (self.bar().to_string(), true),
                "Volume slider" => (if self.ruler() { "Ruler" } else { "Classic" }.to_string(), true), // (volume.rs)
                PLATES => (if self.plates() { "On" } else { "Off" }.to_string(), true), // (screen.rs)
                FROSTED => (if self.frosted() { "On" } else { "Off" }.to_string(), true), // (themes/look.rs)
                "Cursor" => (self.cursor_pref().to_string(), true), // (cursor.rs)
                "Keyboard focus" => (if self.kbd_on() { "On" } else { "Off" }.to_string(), true), // (kbd.rs)
                "Mic button" => (if self.store.get("netherflow.micbtn") == "On" { "On" } else { "Off" }.to_string(), true), // (voice.rs, voice_nav)
                _ => self.part_row(label).map_or((String::new(), false), |cur| (cur, true)), // (a part's own row, built in its own file)
            };
            let (names, note) = if label == "Privacy" && self.about_counted() { (&["Counted once"][..], crate::about::COUNTED_NOTE) } else { (names, note) }; // (counted: about.rs)
            let kind = match label {
                "Update" => Kind::Pill(self.update_pill()), // (as things stand: update.rs)
                "Skip back / forward" => Kind::Step(1, 60, " s"),
                "Hold to move" => Kind::Step(1, 10, " s"), // (the island's long press: island.rs)
                "Lyrics font" => Kind::Seg(crate::fonts::row_names(names)), // (and the user's own fonts: fonts.rs)
                crate::fonts::EMOJI_ROW => Kind::Seg(crate::fonts::emoji_names()), // (the user's own emoji fonts: fonts.rs)
                _ => Kind::Seg(names),
            };
            let note = if label == "Update" { self.update_note() } else if label == "Lyrics animation" && self.extreme_on() { format!("{note} (With Extreme lyrics off.)") } else { note.to_string() };
            Row { label, kind, cur, note, live, soon: vec![] }
        })
        .collect();
        if let Some(i) = out.iter().position(|r| r.label == "Show").filter(|_| self.view() == "Visualiser") {
            out.insert(i + 1, Row { label: "Visualiser", kind: Kind::Seg(VIS), cur: self.vis_pick().to_string(), note: crate::vis::NOTE.to_string(), live: true, soon: vec![] });
        }
        // (Extreme lyrics' rows are the mood menu's alone — the user's word, 22 Dec: "i don't want the extreme lyrics stuff
        // to be in the settings cause the mood settings already have them"; the search still finds them: search_rows)
        self.paused_rows(&mut out); // (under Paused screen, its own words or picture: paused.rs)
        self.voice_rows(&mut out); // (voice.rs: the Voice pack row's choices as they stand — Get, how far it's got, Remove)
        self.island_rows(&mut out); // (Island position: Done while the island's being moved — island.rs)
        self.ovl_rows(&mut out); // (the lyrics overlay's options, while it's on: overlay.rs)
        let bg = self.store.get("netherflow.islandbg"); // (the island's ground's own rows, as it's picked: island.rs)
        out.retain(|r| match r.label {
            "Island colour" => bg == "Colour",
            "Island picture" => bg == "Picture",
            "Island video" => bg == "Video",
            "Island scene" => bg == "Background",
            "Island brightness" => matches!(bg, "Colour" | "Picture" | "Video" | "Background"),
            _ => true,
        });
        self.sync_rows(&mut out); // (Sync: On while it's on — sync.rs)
        self.sing_rows(&mut out); // (sing.rs: the AI karaoke row's choice as it stands — Get, how far it's got, Remove — or none)
        self.race_rows(&mut out); // (3D race, under Theme in Redline — race.rs)
        self.tiles_rows(&mut out); // (Tiles, right under Theme: tiles.rs)
        out.retain(|r| r.label != "Theme"); // (picked in the mood menu, its cards — not here too, at the user's word: what goes under it stays)
        out.retain(|r| r.label != "Kept song starts" || self.ahead_row("Instant start").as_deref() != Some("Off")); // (shown while Instant start is on: ahead.rs)
        out.retain(|r| r.label != crate::takeover::ROW || self.takeover_found()); // (shown while the current app's storage is on this computer: takeover.rs)
        if let Some(i) = out.iter().position(|r| r.label == "Beat on the screen edges") {
            for (k, r) in self.edges_rows().into_iter().enumerate() {
                out.insert(i + 1 + k, r); // (the edges' look and size, Rim's own rows, while they're on: edges.rs)
            }
        }
        self.knobs_take(&mut out); // (a row a knob has taken over: its kind and value — knobs.rs)
        out
    }

    /// The mood menu's rows, under its moods: the background, how finely it's drawn, whether it moves with the bass; then
    /// its own knobs that show now (knobs.rs).
    pub fn mood_rows(&self) -> Vec<Row> {
        let mut rows = self.mood_base();
        rows.extend(self.knob_rows(crate::knobs::Door::Moods));
        rows
    }

    /// … less its knobs.
    pub(crate) fn mood_base(&self) -> Vec<Row> {
        let row = |label, names: &'static [&'static str], cur: &str, note: &str, live, soon| Row { label, kind: Kind::Seg(names), cur: cur.to_string(), note: note.to_string(), live, soon };
        let mut rows = vec![
            row("Background", BACKGROUNDS, self.kept_bg(), "What's behind the app. Gradient is the lightest.", true, BACKGROUNDS.iter().copied().filter(|b| crate::gfx::scene(b).is_none()).collect()),
            row("Background quality", BGQ_ROW, if self.bgq().still { "Off" } else { "On" }, "On: it moves. Off: it stands still and saves battery.", true, vec![]),
            row("Background beat", &["Off", "On"], if self.bg_beat() { "On" } else { "Off" }, "The background swells with the bass.", true, vec![]),
            row(crate::gallery::ROW, &["Backgrounds"], "", "Pictures and videos to download as your background.", true, vec![]),
        ];
        if self.mood_pref() == "Custom" {
            rows.insert(1, self.custom_row()); // (Your colours, under Background while the mood is Custom: moods.rs)
        }
        if self.background() == "Cover" {
            rows.insert(1, row(COVER_LYRICS, &["On", "Off"], if self.cover_lyrics() { "On" } else { "Off" }, "On: lyrics over the cover. Off: the cover alone.", true, vec![]));
        }
        if let Some(r) = self.word_row() {
            rows.insert(1, r); // (Your word, under Background while Soul is picked: word.rs)
        }
        self.knobs_take(&mut rows);
        rows
    }

    /// The quality in force: the one picked, else the one the app stepped down to by itself, else its sharpest (Low on a
    /// modest computer).
    pub fn bgq(&self) -> &'static Bgq {
        if phone_card() {
            let by = |k: &str| BGQ.iter().find(|q| q.name == self.store.get(k));
            return by("netherflow.bg").or_else(|| by("netherflow.bgauto").filter(|q| !q.still)).unwrap_or(&BGQ[3]);
        }
        let by = |k: &str| BGQ.iter().find(|q| q.name == self.store.get(k));
        by("netherflow.bg").or_else(|| by("netherflow.bgauto").map(|q| if q.still { &BGQ[5] } else { q })).unwrap_or_else(|| &BGQ[if self.soft { 6 } else if modest() || crate::perf::built_in() { 5 } else { 0 }]) // (software graphics: Off until the user turns it On; a bgauto of Off from before: Low; the graphics built into the processor: Low — Extreme+ there was 172 ms a frame at 1920 x 1200, Balanced 15: over the 11 ms step-down, a jump a few seconds in)
    }

    /// The backdrop too much for this computer (the page's checkSpeed): under 40 frames a second twice running, over
    /// 2.5 seconds of drawing it each, is a quality step down, remembered — only while the quality is the app's own
    /// pick (Extreme lyrics go on at any: extreme.rs). `gap`: this frame's share of the clock; `moving`: the backdrop
    /// is being drawn.
    pub fn check_speed(&mut self, gap: f32, moving: bool) {
        // (a page, theme or background just changed — or the app just started: its first 2 seconds not counted, a burst
        // of first drawing that isn't the backdrop's own cost)
        let on = (self.home, self.panel, self.page.clone(), self.theme_name(), self.background());
        if on != self.speed_on {
            self.speed_on = on;
            self.speed = (0, -2., 0);
            crate::perf::card_ms_clear();
        }
        if !moving || !self.store.get("netherflow.bg").is_empty() || phone_card() {
            self.speed = (0, self.speed.1.min(0.), 0);
            crate::perf::card_ms_clear(); // (old samples never judged after a pause)
            return;
        }
        self.speed.1 += gap.min(0.1); // (one long pause — a song loading, say — counted as a short one)
        if self.speed.1 <= 0. {
            crate::perf::card_ms_clear();
            return;
        }
        self.speed.0 += 1;
        // (the graphics built into the processor, with the card's clock: what a frame costs it, looked at each second — a
        // frame rate there can be 60 with the card all but full, and the PC lagging round it)
        let card = if crate::perf::built_in() && self.speed.1 >= 1. { crate::perf::card_ms() } else { None };
        if card.is_none() && self.speed.1 < 2.5 {
            return;
        }
        let name = self.bgq().name;
        let next = card.and_then(|ms| step_down_card(name, ms)).or_else(|| step_down(name, self.speed.0 as f32 / self.speed.1));
        self.speed = (0, 0., if next.is_some() { self.speed.2 + 1 } else { 0 });
        crate::perf::card_ms_clear();
        // (once could be a passing hitch)
        if let (Some(q), true) = (next, self.speed.2 >= 2) {
            self.speed.2 = 0;
            self.store.set("netherflow.bgauto", q);
            self.drawn[0][0] = -1.;
        }
    }

    /// What a million pixels of `bg` cost this phone's graphics at their quickest (ms), as the app itself timed them there
    /// (android.rs) — never by the phone's name —: none while it hasn't.
    pub fn phone_ms(&self, bg: &str) -> Option<f32> {
        self.store.get("netherflow.bgcosts").split(';').find_map(|x| x.split_once('=').filter(|x| x.0 == bg)?.1.parse().ok())
    }
    pub fn phone_known(&self) -> bool {
        self.phone_ms(self.background()).is_some()
    }
    pub fn phone_learnt(&mut self, of: &str, ms: f32) {
        let was = self.store.get("netherflow.bgcosts");
        self.store.set("netherflow.bgcosts", format!("{of}={ms:.2};{was}"));
    }
    /// … whether it was tried, learnt or not (phone.rs, phone_bar); and kept so, untold.
    pub fn phone_tried(&self) -> bool {
        let bg = self.background();
        self.store.get("netherflow.bgcosts").split(';').any(|x| x.split_once('=').is_some_and(|x| x.0 == bg))
    }
    pub fn phone_untold(&mut self) {
        let was = self.store.get("netherflow.bgcosts");
        self.store.set("netherflow.bgcosts", format!("{}=?;{was}", self.background()));
    }
    /// The pixels a point `bg` is drawn at on this phone: what its quality asks (phone_px); where the person hasn't picked
    /// one, no more than these graphics have the time for at 30 pictures a second (phone.room: a quarter of it, or over a
    /// third where its work waits behind the screens' own — android.rs), but .9 anyway, 1.6.5's own, while they still draw it
    /// 30 times a second (not under .6, .75 where its edges are hard); and .9 at the most while the app doesn't know yet.
    pub fn phone_dots(&self, bg: &str) -> f32 {
        let px = phone_px(bg, self.bgq());
        if px.is_infinite() || !self.store.get("netherflow.bg").is_empty() && !self.bgq().still {
            return px;
        }
        let most = self.phone_ms(bg).map_or(0.9, |ms| {
            let within = |t: f32| (t * 1e6 / (ms * self.phone.area)).sqrt();
            within(self.phone.room).max(within(25.).min(0.9)).max(if px >= 2. { 0.75 } else { 0.6 })
        });
        px.min(most)
    }
    /// The background too dear for these graphics at 60 pictures a second, over an eighth of their time: 30.
    pub fn phone_slow(&self, ppp: f32) -> bool {
        let (bg, px) = (self.background(), self.phone_dots(self.background()).min(ppp));
        self.phone_ms(bg).is_none_or(|ms| ms * self.phone.area * px * px / 1e6 > 2.1)
    }
    /// The frosted panel behind the controls and the header's icons (PLATES): as picked, whatever the background (the
    /// user's word, 22 Dec: it turned itself off with another); until picked, On with Glass and the ASCII backgrounds alone.
    pub fn plates(&self) -> bool {
        match self.store.get("netherflow.plates") {
            "" => self.glass() && !self.still || self.background().starts_with("ASCII"),
            v => v == "On",
        }
    }

    /// Settings › Frosted panels: every panel and menu in the frosted background's look (themes/look.rs frost); Off until
    /// picked.
    pub fn frosted(&self) -> bool {
        self.store.get("netherflow.frosted") == "On"
    }

    /// The volume's look (Volume slider): the ruler, ticks sliding under a needle (volume.rs), or Classic, the line and
    /// its dot it was before — the user's word, 22 Dec: "an option for the volume slider classic and this new one".
    pub fn ruler(&self) -> bool {
        self.store.get("netherflow.volslider") != "Classic"
    }

    /// The background as drawn.
    pub fn background(&self) -> &'static str {
        if self.qn.is_empty() { self.kept_bg() } else { crate::q::SCENE }
    }

    /// The background as kept, where it's built here (Smoke for one taken out since); none kept: Tide (the user's word,
    /// 29 Dec: "make the default background to TIDE"; Smoke till then).
    pub fn kept_bg(&self) -> &'static str {
        if let Some(own) = self.theme_scene() {
            return own; // (a theme's own scene, while it's on and no background is picked over it: themes.rs)
        }
        let v = self.store.get(if self.theme().is_some() { "netherflow.skinbg" } else { "netherflow.theme" });
        if v == crate::extreme::mv::OWN && std::path::Path::new(self.store.get(crate::extreme::mv::OWN_KEY)).is_file() {
            return crate::extreme::mv::OWN; // (the Gallery's video: never in the list; an old Your video's link plays behind Extreme lyrics instead)
        }
        if v.is_empty() {
            return BACKGROUND;
        }
        bg_named(v).filter(|b| crate::gfx::scene(b).is_some()).unwrap_or("Smoke")
    }

    /// The mood as kept: one of them by name, or Auto (each song's own, from its cover); none kept: Rise (moods.rs, MOOD).
    pub fn mood_pref(&self) -> &'static str {
        match self.store.get("netherflow.mood") {
            "" => moods::MOOD,
            "Custom" => "Custom",
            moods::SWING_NAME => moods::SWING_NAME,
            v => moods::find(v).map_or("Auto", |k| moods::MOODS[k].name),
        }
    }

    /// The colours now: the cover's while the mood is Auto and it gave some, else the mood's.
    pub fn mood_now(&self) -> moods::Mood {
        if !self.qn.is_empty() {
            return crate::q::mood();
        }
        if let Some(m) = self.theme_mood() {
            return m; // (a theme's colours, while it's on: themes.rs)
        }
        self.mood_tried().or(self.auto).unwrap_or(moods::MOODS[self.mood]) // (one tried on in the mood menu: spread/moods.rs)
    }

    /// Whether the lyrics show over the Cover background's cover (its row, under Background while Cover is picked).
    pub fn cover_lyrics(&self) -> bool {
        self.store.get("netherflow.coverlyrics") != "Off"
    }

    /// Side by side laid out: the cover in one half, the lyrics in the other. Not while Extreme lyrics are on: they show
    /// as they do anywhere, the cover as the Cover background's (the user's word, 22 Dec).
    pub fn side_by(&self) -> bool {
        self.background() == SIDE && !self.extreme_on()
    }

    pub fn bg_beat(&self) -> bool {
        self.store.get("netherflow.bgbeat") == "On"
    }

    /// The Visualiser's look as kept: one of them, or Auto (kept as "Auto"); none kept is Ether (the user's: "make the
    /// default one to ether").
    pub fn vis_pick(&self) -> &'static str {
        vis_kept(self.store.get("netherflow.vis"))
    }

    /// A row's choice pressed: done and kept, or said not to be built yet.
    pub fn set(&mut self, ctx: &egui::Context, label: &'static str, v: String) {
        if self.setpanel_set(label, &v) {
            return; // (Hide, Pin, Show hidden, Reset page order: knobs/setpanel.rs)
        }
        if self.knobs_set(label, &v) || self.customize_set(ctx, label) {
            return; // (Customize's choices, the rows they've taken over, its own rows: knobs.rs)
        }
        if label == "Background" {
            crate::crash::FELL.store(false, std::sync::atomic::Ordering::Relaxed); // (one the app fell over on: tried again)
        }
        match label {
            "Settings" => self.store.set("netherflow.setmode", if v == "Advanced" || v == YOURS { v } else { String::new() }),
            "Interface size" if SIZES.contains(&v.as_str()) => {
                ctx.set_zoom_factor(zoom(&v));
                self.store.set("netherflow.uisize", if v == "100%" { String::new() } else { v });
            }
            "Skip back / forward" => {
                let n = v.parse::<i32>().unwrap_or(10).clamp(1, 60);
                self.store.set("netherflow.jump", if n == 10 { String::new() } else { n.to_string() });
            }
            crate::intro::ROW => self.store.set(crate::intro::KEY, if v == "Off" { "Off" } else { "" }),
            "Daily lines" => self.store.set("netherflow.dailylines", if v == "Off" { "Off" } else { "" }),
            SEARCH_HOME => self.store.set("netherflow.homesearch", if v == "Off" { "Off" } else { "" }),
            "Top buttons" => self.store.set("netherflow.topbtns", if v == "Names" { "Names" } else { "" }),
            "Open the player when a song starts" => self.store.set("netherflow.openplayer", if v == "Off" { "Off" } else { "" }),
            "Home" if HOME_ROWS.contains(&v.as_str()) => self.store.set("netherflow.homerows", v),
            "Folders on the home screen" => {
                self.folders = v == "On";
                self.store.set("netherflow.folders", if self.folders { "On" } else { "" });
            }
            "Keyboard focus" => self.store.set("netherflow.kbdfocus", if v == "On" { "On" } else { "" }),
            "Mic button" => self.store.set("netherflow.micbtn", if v == "On" { "On" } else { "" }),
            "Volume slider" => self.store.set("netherflow.volslider", if v == "Classic" { "Classic" } else { "" }),
            "Show" => self.store.set("netherflow.view", if v == "Cover" || v == "Visualiser" { v } else { String::new() }),
            "Visualiser" if VIS.contains(&v.as_str()) => self.store.set("netherflow.vis", if v == "Ether" { String::new() } else { v }),
            "Mood" if v == "Custom" => self.custom_on(), // (your own three colours: moods.rs)
            "Mood" if v == moods::SWING_NAME => self.store.set("netherflow.mood", moods::SWING_NAME), // (every mood in turn, glided through: moods.rs)
            "Your colours" => self.custom_set(&v),
            crate::word::ROW => self.word_set(&v), // (word.rs)
            crate::extreme::mv::LINK => self.own_set(&v), // (extreme/mv.rs)
            crate::gallery::ROW => self.gallery_open(0), // (gallery.rs)
            "Mood" => {
                // (a mood by its name; anything else: Auto)
                let k = moods::find(&v);
                self.mood = k.unwrap_or(self.mood);
                self.store.set("netherflow.mood", k.map_or("Auto", |k| moods::MOODS[k].name));
            }
            "Background quality" if v == "On" && !self.bgq().still => {} // (on already: the quality in force kept — a theme's own need too)
            "Background quality" if v == "On" => {
                // (on again: the app's own pick, afresh from the sharpest; on software graphics Low, kept as the user's own pick)
                self.store.set("netherflow.bg", if self.soft { "Low" } else { "" });
                self.store.set("netherflow.bgauto", "");
                self.drawn[0][0] = -1.;
            }
            PLATES if v == "On" || v == "Off" => self.store.set("netherflow.plates", v),
            FROSTED if v == "On" || v == "Off" => self.store.set("netherflow.frosted", v),
            "Theme" | "Background" | "Background quality" | "Agent" if self.themes_set(ctx, label, &v) => {} // (themes.rs)
            "Background" if (BACKGROUNDS.contains(&v.as_str()) || v == crate::extreme::mv::OWN) && crate::gfx::scene(&v).is_some() => {
                self.store.set("netherflow.theme", v); // (by its name, the default's too: a pick stays what it is)
                self.drawn[0][0] = -1.; // (a still backdrop: drawn afresh)
            }
            "Background" => {} // (every background is built: a name that isn't one does nothing)
            // (a phone's own pick again, as it came: as sharp as its graphics keep up with — phone_dots)
            "Background quality" if phone_card() && v == "High" => {
                self.store.set("netherflow.bg", "");
                self.store.set("netherflow.bgauto", "");
                self.drawn[0][0] = -1.;
            }
            "Background quality" if BGQ_NAMES.contains(&v.as_str()) => {
                if v.starts_with("Extreme") {
                    self.say("Extreme: the backdrop at its sharpest".to_string()); // (Extreme lyrics and Redline's race: both built — extreme.rs, race.rs)
                }
                self.store.set("netherflow.bg", v);
                self.drawn[0][0] = -1.; // (a still backdrop: drawn afresh)
            }
            "Background beat" => self.store.set("netherflow.bgbeat", if v == "On" { "On" } else { "" }),
            COVER_LYRICS => self.store.set("netherflow.coverlyrics", if v == "Off" { "Off" } else { "" }),
            "Beat style" if crate::cover::BEATS.contains(&v.as_str()) => self.store.set("netherflow.beat", if v == "Wave" { String::new() } else { v }),
            "Timeline" if crate::timeline::BARS.contains(&v.as_str()) => self.store.set("netherflow.bar", if v == "Spectrum" { String::new() } else { v }),
            "Theme" if v == "NetherFlow" => {}
            "Theme" => {} // (every theme is built: a name that isn't one does nothing)
            "Cursor" => self.cursor_set(&v), // (cursor.rs)
            _ if self.part_set(ctx, label, &v) => {}
            _ => self.say(format!("{label}: not built yet")),
        }
    }

    /// The panel: under the header at the right, as tall as the window lets it, moved by the wheel. `btn`: the header's
    /// button that opens it (a press there is the button's own, not a press outside).
    /// For the tests: Settings' rows in order, and those not built yet (only the Update rows wait: on how the app is
    /// shipped).
    pub fn settings_plain(&self) -> String {
        let rows = self.setting_rows();
        format!("   plain: {} | unbuilt {:?}", rows.iter().map(|r| r.label).collect::<Vec<_>>().join(", "), rows.iter().filter(|r| !r.live).map(|r| r.label).collect::<Vec<_>>())
    }

    /// Settings' and the mood menu's notes laid out ahead, the k-th eight of them (smooth.rs's ahead): where their lines
    /// break is kept then (ui.rs's kept_breaks), so the panel's first opening lays each note out once, not once for every
    /// word in it (~27 ms of its first frame). False: those were the last. (Eight a step: a note takes a tenth of a
    /// millisecond, all of them read again for each step more than eight of them do — one a step, a still window went on
    /// drawing for 20 s after every start)
    pub fn note_ahead(&self, c: &Cx, k: usize) -> bool {
        let rows = |menu: bool| if menu { self.extreme_rows(self.themes_rows(self.pictures_rows(self.mood_rows()), true), "Background quality") } else { self.themes_rows(self.setting_rows(), false) };
        let notes: Vec<(String, f32)> = [false, true].into_iter().flat_map(|menu| rows(menu).into_iter().filter(|r| !r.note.is_empty()).map(move |r| (r.note, (if menu { 480f32 } else { 380. }).min(c.w - 32.) - 52.))).collect();
        for (note, tw) in notes.iter().skip(k * 8).take(8) {
            txt(note, 8.75, Fam::Mono, look::panel_ink().map_or(c.th.ink(0.5), |i| fade(i, 0.5))).ls(0.02).lh(14.).wrap(*tw).galley(&c.p); // (as settings() lays it out)
        }
        (k + 1) * 8 < notes.len()
    }

    pub fn settings(&mut self, ui: &mut egui::Ui, c: &Cx, acts: &mut Vec<Act>, pressed: Option<Pos2>, btn: Rect) {
        // (the mood menu is this panel too: its moods where Settings has Back, then rows of its own; in the middle; and
        // Customize, Settings' third mode: a page for each part of the app — knobs.rs)
        let menu = self.panel == Some(Panel::Moods);
        let cz = !menu && self.custom;
        let id = if menu { "moods" } else if cz { "customize" } else { "settings" }; // (its coming in, its pages)
        let (ctx, mut p, th, w, h, ppp) = (c.ctx.clone(), c.p.clone(), c.th, c.w, c.h, c.ppp);
        let k = shown(&ctx, id, self.t); // (coming in: all of it faded)
        p.multiply_opacity(k);
        // (the search line's words: the mood menu keeps the Background row, its choices those whose name has the words; Settings filters below,
        // by sections: pfind.rs; Customize's line is Settings' own — Esc clears it first, as there)
        let fkey = if menu { "moods" } else { "settings" };
        let (words, typed) = pfind::begin_keep(&ctx, fkey, !menu && self.knob(FIND_ROW) == "Keeps it"); // (kept while it's closed, if you like: knobs/setpanel.rs)
        let mut at: std::collections::HashMap<&'static str, &'static str> = Default::default(); // (Customize: each row's page)
        let rows = if menu {
            self.mood_rows()
        } else if cz {
            self.setpanel_custom(self.custom_pages()).into_iter().map(|(g, r)| { at.insert(r.label, g); r }).collect() // (your hidden pages out: knobs/setpanel.rs)
        } else if words.is_empty() {
            self.setting_rows()
        } else {
            self.search_rows()
        };
        let rows = if menu { self.pictures_rows(rows) } else { rows }; // (your pictures' own rows under Background, while it's Pictures: edges/pictures.rs)
        let rows = if cz { rows } else { self.themes_rows(rows, menu) }; // (a theme's own rows: themes.rs — Customize has them already)
        let mut rows = if menu { self.extreme_rows(rows, "Background quality") } else { rows }; // (Extreme lyrics' rows after Background quality: extreme.rs)
        // (the mood menu with Extreme lyrics on: the short rows — Emoji, Music video, Video quality, Background beat — before
        // the long Extreme look, whose pages come after theirs — the user's word, 21 Dec: "make the settings 5 and 6 be
        // settings 3 and 4 and vise versa")
        if let Some(a) = rows.iter().position(|r| r.label == "Extreme look").filter(|_| menu) {
            let look = rows.remove(a);
            let to = rows.iter().position(|r| r.label == "Background beat").or_else(|| rows.iter().rposition(|r| crate::extreme::LABELS.contains(&r.label))).map_or(rows.len(), |j| j + 1);
            rows.insert(to, look);
        }
        self.knobs_take(&mut rows); // (a theme's rows and Extreme lyrics' a knob has taken over too: knobs.rs)
        if menu && !words.is_empty() {
            // (and its other rows named so, or with a note so: Extreme lyrics, Background beat …)
            rows.retain(|r| r.label == "Background" || pfind::score(r.label, "", &r.note, &words).is_some());
            for r in rows.iter_mut().filter(|r| r.label == "Background") {
                if let Kind::Seg(ns) = r.kind {
                    r.kind = Kind::Seg(pfind::names(ns.iter().copied().filter(|n| pfind::has(n, &words)).collect()));
                }
            }
            rows.retain(|r| !matches!(r.kind, Kind::Seg(ns) if ns.is_empty()));
        }
        if !menu && !words.is_empty() {
            narrow(&mut rows, &words);
        }
        let pw = if menu { 480f32 } else { 380. }.min(w - 32.);
        let tw = pw - 52.; // (a row's words: less the panel's border and padding, the row's own padding and a little more)
        let chip_w = |name: &str| txt(name, 10., Fam::Mono, th.ink).ls(0.1).up().css_width(&p) + 28. + look::wider(B::Seg).iter().sum::<f32>(); // (Redline's slants wider: themes/look.rs)
        // (Settings your way: its notes, the room between its rows, one long list — knobs/setpanel.rs)
        let (notes, tips) = (menu || self.knob(NOTES_ROW) == "Shown", !menu && self.knob(NOTES_ROW) == "Only for the row you point at");
        let gap = self.row_gap();
        let long = !menu && self.knob(LIST_ROW) == "One long list";

        // (under Update: what's new, in a box of its own — about/news.rs —, which takes the wheel over it)
        let news = crate::about::news::high(crate::ui::panel_max(w, h));
        if !menu && !cz {
            self.news_wheel(&ctx);
        }

        // every row measured first: what it gives to press (boxes from the row's left, the block's top), its note
        let measure = |rows: &[Row]| -> Vec<Laid> {
            rows.iter()
                .map(|r| {
                    let (boxes, bh) = match &r.kind {
                        Kind::Seg(names) | Kind::Ticks(names) | Kind::Order(names) => {
                            let (mut x, mut y, mut out, bh) = (0f32, 0f32, Vec::new(), 32. + look::seg_taller()); // (a theme's taller: themes/look.rs)
                            for n in names.iter() {
                                let dot = r.label == "Your rim colours" || r.label == "Island colour" || r.label == "Your colours" && *n != "Reset" || *n == "Yours" && crate::knobs::find(r.label).is_some_and(crate::knobs::colour);
                                let cw = chip_w(n) + if dot { 20. } else { 0. }; // (its dot and the gap: edges.rs, moods.rs, knobs.rs)
                                let cw = if r.label == "Lyrics font" || r.label == "Overlay font" { crate::fonts::chip_w(&p, n).unwrap_or(cw) } else { cw }; // (each in its own pair: fonts.rs)
                                if x > 0. && x + cw > tw + 0.5 {
                                    (x, y) = (0., y + bh + 6.);
                                }
                                out.push(Rect::from_min_size(pos2(x, y), vec2(cw, bh)));
                                x += cw + 6.;
                            }
                            (out, y + bh)
                        }
                        Kind::Step(min, _, unit) => {
                            // (− value +, 14 apart: the value at least 4.5 of its "0"s wide, as wide as it is if more)
                            let s = format!("{}{unit}", r.cur.parse::<i32>().unwrap_or(*min));
                            let vw = txt(&s, 15., Fam::Mono, th.a).w(500.).ls(0.12).up().width(&p).max(4.5 * txt("0", 15., Fam::Mono, th.a).w(500.).ls(0.).width(&p));
                            (vec![Rect::from_min_size(pos2(0., 0.), vec2(40., 40.)), Rect::from_min_size(pos2(54., 0.), vec2(vw, 40.)), Rect::from_min_size(pos2(68. + vw, 0.), vec2(40., 40.))], 40.)
                        }
                        Kind::Slide(from, to, _, unit) => {
                            // (the line, then its value at the right: as wide as the widest it can say)
                            let vw = [from, to].iter().map(|n| txt(&format!("{n}{unit}"), 15., Fam::Mono, th.a).w(500.).ls(0.12).up().width(&p)).fold(0., f32::max);
                            (vec![Rect::from_min_size(pos2(0., 0.), vec2((tw - vw - 14.).max(60.), 32.)), Rect::from_min_size(pos2(tw - vw, 0.), vec2(vw, 32.))], 32.)
                        }
                        Kind::Pill(words) => (vec![Rect::from_min_size(pos2(0., 4.), vec2(lbl(words, th.bg).w(500.).el("btn").css_width(&p) + 40. + look::wider(B::Pill).iter().sum::<f32>(), 38.8))], 42.8 + if r.label == "Update" { news } else { 0. }),
                    };
                    let note = (!r.note.is_empty() && notes).then(|| txt(&r.note, 8.75, Fam::Mono, look::panel_ink().map_or(th.ink(0.5), |i| fade(i, 0.5))).ls(0.02).lh(14.).wrap(tw).galley(&p)); // (in a theme's light panel, its ink: themes/look.rs)
                    (boxes, bh, note)
                })
                .collect()
        };
        let lab = lbl("Theme", th.ink).lh_for(16.8); // (a row's name's line: 16.8, a theme's size its own)
        let row_h = |l: &Laid| 1. + 12. + lab + 8. + l.1 + l.2.as_ref().map_or(0., |g| 8. + g.size().y) + 4. + 2. * gap;

        // its pages (the user's: "rather than scrolling down we can swipe left and right"): the room one has — the panel
        // as tall as the window lets it, less Back and the strip of the pages' names
        const STRIP: f32 = 30.;
        const TAG: f32 = 14.; // (a row's small line over its name: its section when found, "not built yet")
        let max_h = if menu { 430f32.min(h - 140.).min(crate::ui::panel_max(w, h)) } else { crate::ui::panel_max(w, h) };
        // (the themes' page with Glass's own row under the cards: as tall as both, where the window has the room)
        let tall = if menu && self.glass() { (h - 140.).min(crate::ui::panel_max(w, h)) } else { max_h };
        let head = if menu { pfind::H } else { back_h() + 2. }; // (the search line atop the mood menu; in Settings it's at Back's right: no room taken)
        let strip_v = if menu { String::new() } else { self.knob(STRIP_ROW) };
        let strip_h = if long { 0. } else if strip_v == "Dots only" { 12. } else { STRIP }; // (one long list: no strip; its dots alone: their line)
        let room = if long { f32::INFINITY } else { (max_h - 22. - head - strip_h - 6.).max(120.) };
        // (a row too tall for a page goes on over the next ones — its choices by whole lines —, its note under its last)
        let first = measure(&rows);
        // (Customize: the row before a page's reset leaves room for it on the part's last page, never a page of its own)
        let tails: Vec<f32> = (0..rows.len()).map(|j| if cz && words.is_empty() && rows.get(j + 1).is_some_and(|n| crate::knobs::is_reset(n.label)) { 8. + row_h(&first[j + 1]) } else { 0. }).collect();
        let mut split = Vec::new();
        for ((r, l), tail) in rows.into_iter().zip(&first).zip(tails) {
            let (names, kind): (&'static [&'static str], fn(&'static [&'static str]) -> Kind) = match r.kind {
                Kind::Seg(n) => (n, Kind::Seg),
                Kind::Ticks(n) => (n, Kind::Ticks), // (a press counts in the whole of it: knobs.rs)
                Kind::Order(n) => (n, Kind::Order),
                _ => (&[], Kind::Seg),
            };
            if 8. + row_h(l) + tail <= room || names.len() < 2 {
                split.push(r);
                continue;
            }
            let bh = l.0[0].height();
            let line = |b: &Rect| (b.top() / (bh + 6.)).round() as usize;
            let note_h = l.2.as_ref().map_or(0., |g| 8. + g.size().y);
            let fit = (((room - 8. - (1. + 12. + lab + 8. + 4. + 2. * gap) - note_h + 6.) / (bh + 6.)).floor() as usize).max(1);
            let lines = line(&l.0[names.len() - 1]) + 1;
            // (its last part with no room for the reset under it: its last line goes on to the reset's page, with it)
            let fit_last = ((room - tail - 8. - (1. + 12. + lab + 8. + 4. + 2. * gap) - note_h + 6.) / (bh + 6.)).floor();
            let more = tail > 0. && fit_last >= 1. && ((lines - 1) % fit + 1) as f32 > fit_last;
            let part = |j: usize| if more && line(&l.0[j]) + 1 == lines { (lines - 1) / fit + 1 } else { line(&l.0[j]) / fit };
            let parts = (lines - 1) / fit + 1 + usize::from(more);
            for k in 0..parts {
                let a = (0..names.len()).find(|&j| part(j) == k).unwrap_or(names.len());
                let b = (0..names.len()).rfind(|&j| part(j) == k).map_or(a, |j| j + 1);
                split.push(Row { label: r.label, kind: kind(&names[a..b]), cur: r.cur.clone(), note: if k + 1 == parts { r.note.clone() } else { String::new() }, live: r.live, soon: r.soon.clone() });
            }
        }
        let rows = split;
        let laid = measure(&rows);
        // the mood menu's moods: a button each (Auto first), as many across as fit, a row as tall as its tallest
        let pref = self.mood_pref();
        let cols = (((pw - 30.) / 142.) as usize).max(1);
        let cw = (pw - 32. - 2. * (cols as f32 - 1.)) / cols as f32;
        let chips: Vec<(&'static str, std::sync::Arc<egui::Galley>)> = std::iter::once("Auto")
            .chain([moods::SWING_NAME]) // (under Auto: every mood in turn, glided through — moods.rs)
            .chain(moods::MOODS.iter().map(|m| m.name))
            .chain(["Custom"]) // (your own three colours, after the moods: moods.rs)
            .filter(|n| menu && self.theme().is_none() && pfind::has(n, &words))
            .map(|n| (n, txt(if n == "Auto" { "Auto | from cover" } else if n == moods::SWING_NAME { "Mood swing | every colour" } else { n }, 10.5, Fam::Mono, if n == pref { th.a } else { th.ink }).ls(0.1).up().lh(16.8).wrap(cw - 43.).galley(&p)))
            .collect();
        let chip_rows: Vec<f32> = chips.chunks(cols).map(|r| r.iter().map(|c| c.1.size().y.max(18.) + 12.).fold(0., f32::max)).collect();
        let gap = if chips.is_empty() { 0. } else { 2. }; // (the menu's grid: 2 between the cards and the moods — a theme's note has its own: themes/cards.rs)
        let cards_h = if menu && words.is_empty() { self.theme_cards_h(&p, pw - 32.) } else { 0. }; // (the themes' cards: themes/cards.rs; not while searching)

        // what goes on the pages, in order: Settings' rows by their sections (GROUPS); the mood menu's
        // themes, moods, backgrounds, your own (colours, word, pictures) and the background's settings ("Settings")
        enum It {
            Cards,
            Chips(usize),
            Row(usize),
            Head(usize), // (one long list: a page's name over its rows — knobs/setpanel.rs)
        }
        let mut items: Vec<(String, It, f32)> = Vec::new(); // (its page's name, what it is, how tall)
        let mut sect: std::collections::HashMap<usize, &'static str> = Default::default(); // (a found row's section)
        if cards_h > 0. {
            items.push(("Themes".into(), It::Cards, cards_h + gap));
        }
        for (k, hgt) in chip_rows.iter().enumerate() {
            items.push(("Moods".into(), It::Chips(k), hgt + 2.));
        }
        if menu {
            for (i, r) in rows.iter().enumerate() {
                let g = match r.label {
                    "Background" => "Backgrounds",
                    "Glass" => "Themes", // (which glass, under the themes' cards)
                    "Your colours" => "Moods", // (Custom's colours right after the mood chips, on their page)
                    "Your pictures" | "Picture change" | "Picture dim" | "Picture blur" => "Your own",
                    // (Your video's link with the background's settings while Extreme lyrics are on: right under them, in
                    // Background beat's place — the user's word, 21 Dec —, not on the page before the first)
                    l if l == crate::extreme::mv::LINK && self.store.get("netherflow.kinetic") == "On" => "Motion",
                    l if l == crate::word::ROW || l == crate::extreme::mv::LINK => "Your own",
                    _ => "Motion", // (how the background moves, Extreme lyrics: a real name, not "Settings 1" — the user's word, 22 Dec)
                };
                items.push((g.into(), It::Row(i), 8. + row_h(&laid[i]) + if r.live { 0. } else { TAG }));
            }
        } else if cz {
            // (Customize: each part's rows on its page; searching, what it finds together on one page, each with its page's
            // name, the best first)
            let pg = |r: &Row| at.get(r.label).copied().unwrap_or(crate::knobs::START);
            if words.is_empty() {
                for (i, r) in rows.iter().enumerate() {
                    items.push((pg(r).into(), It::Row(i), 8. + row_h(&laid[i]) + if r.live { 0. } else { TAG }));
                }
            } else {
                let mut hit: Vec<(u32, usize)> = rows.iter().enumerate().filter_map(|(i, r)| Some((pfind::score(r.label, &hay(r, pg(r)), &r.note, &words)?, i))).collect();
                hit.sort_by_key(|x| std::cmp::Reverse(x.0)); // (stable: the pages' order among equals)
                for (_, i) in hit {
                    items.push(("Found".into(), It::Row(i), 8. + row_h(&laid[i]) + TAG));
                    sect.insert(i, pg(&rows[i]));
                }
            }
        } else {
            // (searching: what it finds together on one page, each with its section, the best first)
            for (i, g) in if words.is_empty() { vec![] } else { found(&rows, &words) } {
                items.push(("Found".into(), It::Row(i), 8. + row_h(&laid[i]) + TAG));
                sect.insert(i, g);
            }
            for (g, rs) in joined(self.set_sections(&rows)).into_iter().filter(|_| words.is_empty()) { // (Yours first, your order: knobs/setpanel.rs)
                for r in rs {
                    let i = rows.iter().position(|x| std::ptr::eq(x, r)).unwrap_or(0);
                    items.push((g.into(), It::Row(i), 8. + row_h(&laid[i]) + if r.live { 0. } else { TAG }));
                }
            }
        }
        // (a group taller than the room: Settings' next page takes its first row's name, never a number — the user's word,
        // 22 Dec; the mood menu's too: its moods' next page "More moods")
        let mut order: Vec<&str> = Vec::new();
        for it in &items {
            if !order.contains(&it.0.as_str()) {
                order.push(&it.0);
            }
        }
        let mut pages: Vec<(String, Vec<usize>, f32)> = Vec::new(); // (its name, its items, how tall)
        let label = |k: usize| match &items[k].1 { It::Row(i) => rows[*i].label, _ => "" };
        let link_h = 8. + measure(&[self.link_row()]).first().map_or(0., |l| row_h(l)); // (the Video link's row as it would be: Extreme lyrics keep its room)
        for g in &order {
            let room = if *g == "Themes" { room + tall - max_h } else { room };
            let mut cut: Vec<(Vec<usize>, f32)> = vec![(Vec::new(), 0.)];
            for (k, it) in items.iter().enumerate().filter(|(_, it)| it.0 == *g) {
                // (Extreme lyrics and the Video link under them on one page: the link's room kept under them whether
                // they're on or off, so turning them on never moves them to another page — the user's word, 21 Dec:
                // "when i select extreme lyrics it is going from settings 1 to settings 2"; and "where is the link option ???")
                let keep = if label(k) == "Extreme lyrics" { link_h } else { 0. };
                let under = label(k) == crate::extreme::mv::LINK && cut.last().is_some_and(|l| l.0.last().is_some_and(|&p| label(p) == "Extreme lyrics"));
                if !under && cut.last().is_some_and(|l| !l.0.is_empty() && l.1 + it.2 + keep > room) {
                    cut.push((Vec::new(), 0.));
                }
                let last = cut.last_mut().unwrap();
                last.0.push(k);
                last.1 += it.2;
            }
            // (Settings: one row alone on a group's last page — the page before gives it its own last, as the phone's does;
            // Customize's reset alone, whatever the page before is left with)
            let n = cut.len();
            let reset = n > 1 && cz && crate::knobs::is_reset(label(cut[n - 1].0[0])) && cut[n - 2].0.last().is_some_and(|&k| cut[n - 1].1 + items[k].2 <= room);
            if !menu && n > 1 && cut[n - 1].0.len() == 1 && cut[n - 2].0.len() > if reset { 1 } else { 2 } {
                let k = cut[n - 2].0.pop().unwrap();
                cut[n - 2].1 -= items[k].2;
                cut[n - 1].0.insert(0, k);
                cut[n - 1].1 += items[k].2;
            }
            // (a next page's name: its first row's; a row or the moods carrying on from the page before, "More …"; short enough
            // for the strip)
            let mut before = "";
            for (j, (ks, hh)) in cut.into_iter().enumerate() {
                let l = ks.first().map_or("", |&k| label(k));
                let more = match l {
                    "Background" => "backgrounds".to_string(),
                    "Extreme look" => "looks".to_string(),
                    "" => g.to_lowercase(),
                    l => l.to_lowercase(),
                };
                let name = if j == 0 {
                    g.to_string()
                } else if l.is_empty() || l == before {
                    format!("More {more}")
                } else {
                    l.to_string()
                };
                let free = |n: &String| !pages.iter().any(|pg| pg.0 == *n);
                let name = [name, format!("Even more {more}")].into_iter().find(|n| j == 0 || free(n)).unwrap_or_else(|| format!("{g} {}", j + 1));
                before = ks.last().map_or("", |&k| label(k));
                pages.push((name, ks, hh));
            }
        }
        let nothing = !words.is_empty() && items.is_empty();
        if nothing {
            pages.push(("Found".into(), Vec::new(), 30.)); // (a page with nothing on it: its one quiet line)
        }
        // (what was found: Settings' rows; the mood menu's moods and the backgrounds left — a slider of its own one, never
        // "None found" over it: the checker's, 23 Dec)
        let many = |r: &Row| match r.kind {
            Kind::Seg(ns) | Kind::Ticks(ns) | Kind::Order(ns) => ns.len(),
            _ => 1,
        };
        pfind::found(&ctx, fkey, if menu { chips.len() + rows.iter().map(many).sum::<usize>() } else { items.len() });
        // (one long list: every page under its name, on one page that scrolls — knobs/setpanel.rs)
        let mut heads: Vec<String> = Vec::new();
        if long && !nothing {
            const HEAD: f32 = 34.;
            let mut one = (Vec::new(), 0.);
            for (name, ks, hh) in std::mem::take(&mut pages) {
                items.push((name.clone(), It::Head(heads.len()), HEAD));
                heads.push(name);
                one.0.push(items.len() - 1);
                one.0.extend(ks);
                one.1 += HEAD + hh;
            }
            pages.push(("All".into(), one.0, one.1));
        }
        self.setpanel_opens(&ctx, id, &pages.iter().map(|pg| pg.0.clone()).collect::<Vec<_>>()); // (the page it opens on)
        let heights: Vec<f32> = pages.iter().map(|pg| pg.2).collect();
        let ph = (22. + head + strip_h + 6. + swipe::tall(&ctx, id, &heights)).min(tall); // (as tall as the page in sight, gliding with it: swipe.rs)

        let panel = if menu {
            Rect::from_min_size(pos2((w - pw) * 0.5, crate::ui::panel_top(w, h)), vec2(pw, ph))
        } else {
            Rect::from_min_size(pos2(w - c.pad - pw, crate::ui::panel_top(w, h)), vec2(pw, ph))
        };
        let view = panel.shrink(1.);
        // (pressed anywhere else: closed, as the page's panels are — the press still does what it lands on)
        if pressed.is_some_and(|at| !panel.contains(at) && !btn.contains(at)) && !self.presets_open() {
            self.panel = None; // (a press in a preset's panel over it is the panel's: presets.rs)
        }
        let own = look::panel(c, &p, panel, self.still); // (a theme's own panel, and the colours on it: themes/look.rs)
        let th = own.unwrap_or(th);
        if own.is_some() || look::frost(c, &p, panel, 18., k) {
        } else if self.still {
            p.rect_filled(panel, 18., fade(th.bg, 0.96));
            p.rect_stroke(panel, 18., Stroke::new(1., th.ink(0.14)), StrokeKind::Inside);
        } else {
            let px = [panel.min.x * ppp, panel.min.y * ppp, panel.width() * ppp, panel.height() * ppp];
            p.add(gfx::Layer::new(None, vec![gfx::Pane { rect: px, prm: [18. * ppp, 1., 0., 2. + 0.4 * (1. - k)], tint: [self.pal[0][0], self.pal[0][1], self.pal[0][2], 0.72], ..Default::default() }]).callback(c.s));
        }
        ui.interact(panel, egui::Id::unique("settings-panel"), Sense::CLICK | Sense::DRAG); // (nothing under it takes its presses)
        let x0 = panel.left() + 11.;
        let y0 = panel.top() + 11.;
        // Back: the panel closed
        // the pages: their names along the top, swiped round for ever (swipe.rs); the tests' "page:Name", or Update's
        // notification pressed, glides to the one with it
        let strip = Rect::from_min_size(pos2(x0, y0 + head), vec2(pw - 22., strip_h));
        let area = Rect::from_min_max(pos2(view.left(), strip.bottom() + 6.), pos2(view.right(), view.bottom() - 4.));
        let page_of = |name: &str| {
            let has = |k: usize, choice: bool| match items[k].1 {
                It::Row(i) => rows[i].label == name || choice && matches!(&rows[i].kind, Kind::Seg(ns) if ns.contains(&name)),
                It::Chips(ri) => choice && chips.chunks(cols).nth(ri).is_some_and(|r| r.iter().any(|c| c.0 == name)),
                _ => false,
            };
            // (a page by its name — "Moods" the first of "Moods 1", "Moods 2" —, else the one with a row of that name, else
            // with a choice of it)
            pages.iter().position(|pg| pg.0 == name || pg.0.strip_suffix(" 1") == Some(name)).or_else(|| pages.iter().position(|pg| pg.1.iter().any(|&k| has(k, false)))).or_else(|| pages.iter().position(|pg| pg.1.iter().any(|&k| has(k, true))))
        };
        let want = swipe::wanted();
        let go = want.clone().and_then(|n| page_of(&n)).or_else(|| if !menu && !cz && self.update_into_view("Update") { page_of("Update") } else { None }).or(if typed && !words.is_empty() { Some(0) } else { None }); // (what's typed changed: back to the first page)
        // the search line: at Back's right, atop the mood menu; Enter jumps to the first row found
        let first = items.iter().find_map(|it| if let It::Row(i) = it.1 { Some(rows[i].label) } else { None });
        let find_r = if menu { Rect::from_min_size(pos2(x0, y0), vec2(pw - 22., pfind::H)) } else { pfind::beside_back(pos2(x0, y0), pw - 22.) };
        let enter = pfind::line(ui, &p.with_clip_rect(view), &th, &mut self.icons, fkey, find_r, (!menu).then(|| back_w(&p)), if menu { "Find a mood or background" } else if cz { "Find a choice" } else { "Find a setting" }, k);
        // Back: the panel closed (after the search line: its short accent line over the row's hairline)
        // (in Customize: back to Settings, its line cleared; where it is, for the tests' log)
        if !menu && back(ui, &p.with_clip_rect(view), &th, &mut self.icons, "set-back", pos2(x0, y0), view, if cz { "Back: to Settings" } else { "Back: close Settings" }) {
            if cz {
                self.custom = false;
                row_menu_shut(&ctx); // (a row's menu open: closed with it — knobs/setpanel.rs)
                pfind::esc(&ctx, Some(Panel::Settings));
            } else {
                self.panel = None;
            }
        }
        if cz {
            ctx.data_mut(|d| d.insert_temp(egui::Id::unique("customize-back"), pos2(x0, y0) + vec2(back_w(&p), back_h()) * 0.5));
        }
        if let (true, false, Some(l)) = (enter, menu, first.filter(|_| !words.is_empty())) {
            self.open_found(&ctx, acts, l);
        }
        if nothing {
            txt("Nothing found", 10., Fam::Mono, th.ink(0.5)).ls(0.12).up().paint(&p.with_clip_rect(view), pos2(x0 + 10., strip.bottom() + 24.), Align2::LEFT_CENTER);
        }
        let names: Vec<String> = pages.iter().map(|pg| pg.0.clone()).collect();
        if !menu {
            swipe::show(strip_v != "Dots only", strip_v != "Names only"); // (Page strip: knobs/setpanel.rs)
        }
        let pg = swipe::pager(ui, &p, id, area, (!long).then_some((strip, &th)), &names, pw, true, true, go, self.t);
        // (one long list: the wheel over the panel scrolls it; a row or page wanted — found, "page:" — brought to its top)
        let list_h = if long { pages.first().map_or(0., |pg| pg.2) } else { 0. };
        if long {
            if ctx.input(|i| i.pointer.hover_pos()).is_some_and(|at| panel.contains(at)) {
                self.scroll -= ctx.input(|i| i.smooth_scroll_delta.y);
            }
            if let Some(n) = &want {
                let mut y = 0.;
                for &k in pages.first().map_or(&[][..], |pg| &pg.1[..]) {
                    if match items[k].1 { It::Row(i) => rows[i].label == n.as_str(), It::Head(h) => heads[h] == *n, _ => false } {
                        self.scroll = y;
                        break;
                    }
                    y += items[k].2;
                }
            }
            self.scroll = self.scroll.clamp(0., (list_h - area.height()).max(0.));
        }
        let lift = if long { self.scroll } else { 0. };
        let mut tip: Option<(usize, Rect)> = None; // (Only for the row you point at: the row under the pointer)

        let mut held = false;
        for s in &pg.seen {
            let (pc, from) = swipe::begin(ui, &p, area, s);
            let x0 = x0 + s.dx;
            let mut y = area.top() - lift;
            for &k in &pages[s.i].1 {
                let yr = y + 8.; // (a row's top: 8 under the one before)
                match items[k].1 {
                    // (one long list: a page's name over its rows, as the strip says it — plain, its line under it)
                    It::Head(hd) => {
                        let r = txt(&heads[hd], 10., Fam::Mono, th.a).ls(0.12).up().paint(&pc, pos2(x0 + 10., y + 19.), Align2::LEFT_CENTER);
                        pc.rect_filled(Rect::from_min_size(pos2(r.left(), y + 28.), vec2(r.width(), 2.)), 1., th.a);
                    }
                    It::Cards => {
                        self.theme_cards(ui, c, acts, &pc, area, x0, y, pw - 32.); // (themes/cards.rs)
                    }
                    // the moods: each a ball of its colours and its name; the one picked in the mood's colour
                    It::Chips(ri) => {
                        let hgt = chip_rows[ri];
                        for (k, (name, g)) in chips.chunks(cols).nth(ri).unwrap_or(&[]).iter().enumerate() {
                            let b = Rect::from_min_size(pos2(x0 + k as f32 * (cw + 2.), y), vec2(cw, hgt));
                            let seen = b.intersect(area);
                            if !seen.is_positive() {
                                continue;
                            }
                            let sel = *name == pref;
                            let hr = ui.interact(seen, egui::Id::unique(("mood", *name)), Sense::click());
                            ui::keyring(ui, &hr, name);
                            if hr.hovered() {
                                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                            }
                            let over = crate::screen::css(&ctx, egui::Id::unique(("mood-h", *name)), hr.hovered(), 0.2, crate::island::EASE); // (.mchip: .2 s, CSS's ease)
                            if !look::piece(&pc, b, 10., if sel { fade(th.a, 0.2) } else { Color32::TRANSPARENT }, over, if sel { 1. } else { over }) {
                                pc.rect_filled(b, 10., if sel { fade(th.a, 0.18) } else { fade(th.ink, 0.14 * over) });
                            }
                            let at = pos2(b.left() + 17., b.center().y);
                            match moods::MOODS.iter().find(|m| m.name == *name) {
                                Some(m) => swatch(&pc, at, 9., ui::rgb(m.a), ui::rgb(m.b), ui::rgb(m.bg)),
                                None if *name == "Custom" => {
                                    // (its three colours in thirds, as the page's conic-gradient: the text's, the highlight's, the secondary)
                                    let m = self.custom_mood();
                                    ui::conic(&pc, at, 9., &[m.ink, m.a, m.b].map(ui::rgb).iter().flat_map(|c| [*c; 8]).collect::<Vec<_>>(), 0.);
                                }
                                // (Mood swing: the colours it goes through, round its dot)
                                None if *name == moods::SWING_NAME => {
                                    let d = moods::swing_dots();
                                    ui::conic(&pc, at, 9., &d.iter().chain(d.first()).map(|c| ui::rgb(*c)).collect::<Vec<_>>(), 0.);
                                }
                                None => ui::conic(&pc, at, 9., &[0xff4a1c, 0xd4ff1a, 0x5ce9ff, 0xa066ff, 0xff4a1c].map(ui::rgb), 0.),
                            }
                            pc.circle_stroke(at, 8.5, Stroke::new(1., Color32::from_white_alpha(36)));
                            pc.galley(pos2(b.left() + 35., ui::css_top(g, b.center().y - 8.4 * g.rows.len() as f32, None)), g.clone(), th.ink); // (its lines of 16.8 in the middle, its letters where the page's are)
                            if hr.clicked() {
                                acts.push(Act::Set("Mood", name.to_string()));
                                if *name == "Custom" {
                                    crate::swipe::want("Your colours"); // (its colours, the next page: glided to)
                                }
                            }
                        }
                    }
                    It::Row(i) => {
                        let (r, l, y) = (&rows[i], &laid[i], yr);
                        // (a right press on it: its menu — Hide, Pin; pointed at: its note, if that's how you like them — knobs/setpanel.rs)
                        let block = Rect::from_min_size(pos2(x0, y), vec2(pw - 32., items[k].2 - 8.)).intersect(area);
                        if !menu && self.setpanel_hit(&ctx, r.label, &items[k].0, block) && tips {
                            tip = Some((i, block));
                        }
                        let on = pfind::lit(&ctx, fkey, r.label); // (a row just jumped to: a plain fill under it, up and down again)
                        if on > 0. {
                            pc.rect_filled(Rect::from_min_size(pos2(x0, y + 1.), vec2(pw - 32., items[k].2 - 9.)), 8., fade(th.a, 0.16 * on));
                        }
                        // (found by Settings' search: its section on a small line over its name; the name pressed jumps to the row)
                        let sc = sect.get(&i).copied();
                        if sc.is_some() {
                            let name = Rect::from_min_size(pos2(x0, y + 1.), vec2(pw - 32., 12. + TAG + lab + 4.)).intersect(area);
                            if name.is_positive() {
                                let hr = ui.interact(name, egui::Id::unique(("find-row", i)), Sense::click());
                                if hr.hovered() {
                                    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                                }
                                if hr.clicked() {
                                    self.open_found(&ctx, acts, r.label);
                                }
                            }
                        }
                        held |= self.setting_row(ui, &ctx, &pc, &th, area, r, l, lab, x0, y, pw, sc, acts);
                    }
                }
                y += items[k].2;
            }
            swipe::end(ui, &p, area, s, from);
        }
        // (Settings your way: the long list's bar; the note of the row pointed at; a row's menu; the tests' line — knobs/setpanel.rs)
        if long {
            bar(ui, &p.with_clip_rect(view), &th, area.expand(1.), list_h, &mut self.scroll);
        }
        let tip = tip.filter(|_| ctx.data(|d| d.get_temp::<RowMenu>(row_menu_id())).is_none());
        if let Some((i, row)) = tip {
            self.setpanel_tip(&p, &th, view, &rows[i].note, row, tw);
        }
        if !menu {
            let open = self.setpanel_menu(ui, c, &th, panel, acts);
            let first_h = pages.get(swipe::at(&ctx, id)).map_or(0., |pg| pg.2);
            self.setpanel_log(&ctx, id, &names, format!(" | tall {first_h:.0} | scroll {:.0} | tip {} | menu {open}", if long { self.scroll } else { 0. }, tip.map_or("-", |(i, _)| rows[i].label)));
        }
        if !held {
            self.hold = None;
        }
    }
    /// One of Settings' rows (or the mood menu's) on its page, at `y`: its name, what it gives to press, its note. True
    /// while a − or + of it is held.
    #[allow(clippy::too_many_arguments)]
    fn setting_row(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, pc: &egui::Painter, th: &ui::Th, area: Rect, r: &Row, l: &Laid, lab: f32, x0: f32, y: f32, pw: f32, sect: Option<&str>, acts: &mut Vec<Act>) -> bool {
        let (ctx, pc, th) = (ctx.clone(), pc.clone(), *th);
        let mut held = false;
        pc.hline(x0..=x0 + pw - 32., y + 0.5, Stroke::new(1., th.hair()));
        let y = y + self.row_gap(); // (Row spacing: more room above it and under it, or less — knobs/setpanel.rs)
        let lx = x0 + 10.;
        // (its section when found, "not built yet": a small line of their own over the name — never at its right, where a
        // long name runs; the row the taller by it)
        let tag = sect.into_iter().chain((!r.live).then_some("not built yet")).collect::<Vec<_>>().join(" | ");
        let (y, tag_r) = if tag.is_empty() {
            (y, None)
        } else {
            (y + 14., Some(txt(&tag, 9., Fam::Mono, th.ink(0.45)).ls(0.08).up().paint(&pc, pos2(lx, y + 18.), Align2::LEFT_CENTER)))
        };
        let name_r = lbl(r.label, th.ink).line(&pc, pos2(lx, y + 13.), 16.8); // (its line 13 down: the hairline, the row's 12)
        if let (Some(t), Some(_)) = (tag_r, sect) {
            pfind::row_at(&ctx, "settings", t.bottom(), name_r.top()); // (the two as drawn, for the tests' log)
        }
        // (the Update row: its note first, then its button — as the page has it)
        let pill = matches!(r.kind, Kind::Pill(_));
        let note_h = l.2.as_ref().map_or(0., |g| g.size().y);
        let top = y + 21. + lab; // (under the name's line: the row's 8)
        let (by, ny) = if pill { (top + note_h + 8., top) } else { (top, top + l.1 + 8.) };
        if let Some(g) = &l.2 {
            pc.galley(pos2(lx, ui::css_top(g, ny, None)), g.clone(), th.ink(0.5)); // (its letters where the page's are)
        }
        let at = |b: &Rect| b.translate(vec2(lx, by));
        let order = matches!(r.kind, Kind::Order(_)); // (its chips dragged to their places too: knobs/setpanel.rs)
        // a place to press in the panel: the hand over it only where it does something
        let press = |ui: &mut egui::Ui, id: String, b: Rect, name: String, on: bool| -> Option<egui::Response> {
            let seen = b.intersect(area); // (out of sight: pressed nowhere, but Tab reaches it)
            let hr = ui.interact(seen, egui::Id::unique(id), if order { Sense::click_and_drag() } else { Sense::click() });
            ui::keyring(ui, &hr, &name);
            if on && hr.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            Some(hr)
        };
        match &r.kind {
            Kind::Seg(names) | Kind::Ticks(names) | Kind::Order(names) => {
                // (Ticks: each ticked lit; Order: none lit, a press moving it a place earlier — knobs.rs)
                let many = !matches!(r.kind, Kind::Seg(_));
                let boxes: Vec<Rect> = l.0.iter().map(at).collect();
                let chips = if order { self.order_drawn(&ctx, r, names.iter().zip(&l.0)) } else { names.iter().zip(&l.0).collect() }; // (one dragged: drawn last, over the rest)
                for (name, b) in chips {
                    let b = at(b);
                    let sel = if matches!(r.kind, Kind::Ticks(_)) { r.cur.split(" | ").any(|t| t == *name) } else { r.cur == *name };
                    let on = r.live && !r.soon.contains(name) || sel;
                    // (Your rim colours: each button with a glowing dot of its colour before its word, as the page's — edges.rs)
                    let dot = (r.label == "Your rim colours").then(|| self.rim_dot(&th, *name == "Primary"));
                    let mine = if r.label == "Your colours" { self.custom_dot(name) } else if r.label == "Island colour" { self.island_dot() } else { None }; // (Your colours: a swatch of each, as the page's .cc-pick — moods.rs)
                    let say = if dot.is_some() { format!("Rim {} colour", name.to_lowercase()) } else if mine.is_some() { format!("{name} colour") } else if r.label == "Your colours" { "Reset your colours".into() } else { format!("{}: {name}", r.label) };
                    let mine = mine.or_else(|| (*name == "Yours").then(|| self.knob_dot(r.label)).flatten()); // (a colour row's own colour: knobs.rs)
                    let Some(hr) = press(ui, format!("set-{}-{name}", r.label), b, say, on) else { continue };
                    let b = if order { self.order_drag(&ctx, r, names, &boxes, *name, &hr, b, acts) } else { b }; // (held and dragged: with the pointer)
                    let over = ctx.animate_bool_with_time(egui::Id::unique(("set-h", r.label, *name)), on && hr.hovered(), crate::cursor::secs(0.2));
                    let lk = look::button(&pc, &th, b, B::Seg, sel, over, on); // (a theme's own: themes/look.rs)
                    // (no hover of its own, as the page's; picked, its border and word go to the mood's colour over .2 s)
                    let k = crate::screen::css(&ctx, egui::Id::unique(("set-sel", r.label, *name)), sel, 0.2, crate::island::EASE);
                    if lk.is_none() {
                    pc.rect_stroke(b, crate::themes::look::ends(b), Stroke::new(1., ui::mix(if on { th.hair() } else { th.ink(0.07) }, th.a, k)), StrokeKind::Inside);
                    }
                    if let Some(col) = dot {
                        let d = pos2(b.left() + 20., b.center().y);
                        pc.add(egui::epaint::RectShape::filled(Rect::from_center_size(d, vec2(14.7, 14.7)), 7.35, fade(col, 0.6)).with_blur_width(9.));
                        pc.circle_filled(d, 6., col);
                    }
                    if let Some(col) = mine {
                        let d = pos2(b.left() + 14., b.center().y);
                        pc.circle_filled(d, 9., col);
                        pc.circle_stroke(d, 8.5, Stroke::new(1., Color32::from_white_alpha(46)));
                    }
                    let tc = b.center() + vec2(if dot.is_some() || mine.is_some() { 10. } else { 0. }, 0.);
                    if !((r.label == "Lyrics font" || r.label == "Overlay font") && crate::fonts::chip(&pc, name, b, lk.as_ref().map_or(ui::mix(th.ink, th.a, k), |l| l.ink))) {
                    let t = txt(name, 10., Fam::Mono, ui::mix(if on { th.ink } else { th.ink(0.3) }, th.a, k)).ls(0.1).up();
                    match &lk { Some(l) => l.words(&pc, t, tc, Align2::CENTER_CENTER), None => t.paint(&pc, tc, Align2::CENTER_CENTER) };
                    }
                    if hr.clicked() {
                        match many {
                            false => acts.push(Act::Set(r.label, name.to_string())),
                            true => acts.extend(crate::knobs::find(r.label).and_then(|k| crate::knobs::press(k, &r.cur, name)).map(|v| Act::Set(r.label, v))),
                        }
                    }
                }
            }
            Kind::Slide(from, to, step, unit) => {
                // a plain line, the mood's colour up to its dot; pressed or dragged along, or with the keys, on its steps
                let (from, to, step, (b, vb)) = (*from, *to, (*step).max(1), (at(&l.0[0]), at(&l.0[1])));
                let v = r.cur.parse::<i32>().unwrap_or(from).clamp(from, to);
                let k = if to > from { (v - from) as f32 / (to - from) as f32 } else { 0. };
                let hr = ui.interact(b.intersect(area), egui::Id::unique(format!("set-{}-line", r.label)), Sense::click_and_drag());
                ui::keyring(ui, &hr, r.label);
                if r.live {
                    crate::cursor::hand(&hr);
                }
                let at_x = hr.interact_pointer_pos().filter(|_| r.live && (hr.clicked() || hr.dragged())).map(|p| slide_at(b, p.x, from, to, step));
                let keys = ui::slider_keys(ui, &hr, step as f32, (step * 10) as f32);
                let to_v = at_x.or((keys != 0. && r.live).then(|| (v as f32 + keys).clamp(from as f32, to as f32) as i32)).map(|n| (from + (n - from) / step * step).clamp(from, to));
                if let Some(n) = to_v.filter(|n| *n != v) {
                    acts.push(Act::Set(r.label, n.to_string()));
                }
                let (cy, x) = (b.center().y, slide_x(b, k));
                pc.hline(b.left() + SLIDE_IN..=b.right() - SLIDE_IN, cy, Stroke::new(1., th.hair()));
                pc.hline(b.left() + SLIDE_IN..=x, cy, Stroke::new(1., fade(th.a, if r.live { 1. } else { 0.35 })));
                pc.circle_filled(pos2(x, cy), 6., fade(th.a, if r.live { 1. } else { 0.35 }));
                look::dome(&pc, pos2(x, cy), 6., 999.);
                txt(&format!("{v}{unit}"), 15., Fam::Mono, th.a).w(500.).ls(0.12).up().paint(&pc, vb.right_center(), Align2::RIGHT_CENTER);
            }
            Kind::Step(min, max, unit) => {
                let v = r.cur.parse::<i32>().unwrap_or(*min);
                for (dir, b, sign, word) in [(-1, at(&l.0[0]), "−", "less"), (1, at(&l.0[2]), "+", "more")] {
                    let on = if dir < 0 { v > *min } else { v < *max };
                    let Some(hr) = press(ui, format!("set-{}-{word}", r.label), b, format!("{}: {word}", r.label), on) else { continue };
                    let over = crate::screen::css(&ctx, egui::Id::unique(("set-h", r.label, word)), on && hr.hovered(), 0.2, crate::island::EASE);
                    // (hovered or held: its ring and sign in the mood's colour — the page's at once; here over .2 s, CSS's
                    // ease; at its end, the whole of it dimmed)
                    let lit = crate::screen::css(&ctx, egui::Id::unique(("set-step-h", r.label, word)), on && (hr.hovered() || hr.is_pointer_button_down_on()), 0.2, crate::island::EASE);
                    let (ring, ink) = (ui::mix(th.hair(), th.a, lit), ui::mix(th.ink, th.a, lit));
                    let dim = if on { 1. } else { 0.35 };
                    let t = txt(sign, 20., Fam::Mono, fade(ink, dim)).w(400.).ls(0.);
                    if let Some(l) = look::button(&pc, &th, b, B::Step, false, over, on) { l.words(&pc, t, b.center(), Align2::CENTER_CENTER); } else { // (a theme's own: themes/look.rs)
                    look::disc(&pc, b.center(), 19.5, Color32::TRANSPARENT, Stroke::new(1., fade(ring, dim)));
                    t.paint(&pc, b.center(), Align2::CENTER_CENTER);
                    }
                    // (held down, it keeps counting: after a moment, then nine times a second — by 5 once that's gone on a while)
                    if on && hr.is_pointer_button_down_on() {
                        held = true;
                        let step = match self.hold {
                            Some((d, due, n)) if d == dir => (self.t >= due).then(|| (if n > 5 { 5 } else { 1 }, n + 1, 0.11)),
                            _ => Some((1, 0, 0.45)),
                        };
                        if let Some((by, n, wait)) = step {
                            self.hold = Some((dir, self.t + wait, n));
                            acts.push(Act::Set(r.label, (v + dir * by).clamp(*min, *max).to_string()));
                        }
                    }
                }
                // (the value: 500 15 px of the mono face, in the label's capitals and spacing, as the page's b in its .lbl row)
                txt(&format!("{v}{unit}"), 15., Fam::Mono, th.a).w(500.).ls(0.12).up().paint(&pc, at(&l.0[1]).center(), Align2::CENTER_CENTER);
            }
            Kind::Pill(words) => {
                let b = at(&l.0[0]);
                if press(ui, format!("set-{}", r.label), b, words.to_string(), r.live).is_some_and(|hr| hr.clicked()) {
                    acts.push(Act::Set(r.label, String::new()));
                }
                if let Some(k) = look::button(&pc, &th, b, B::Pill, false, 0., r.live) { k.words(&pc, lbl(words, th.bg).w(500.), b.center(), Align2::CENTER_CENTER); } else { // (a theme's own: themes/look.rs)
                pc.rect_filled(b, crate::themes::look::ends(b), fade(th.a, if r.live { 1. } else { 0.3 }));
                lbl(words, th.bg).w(500.).paint(&pc, b.center(), Align2::CENTER_CENTER);
                }
                if r.label == "Update" {
                    let b = Rect::from_min_max(pos2(lx, b.bottom() + crate::about::news::GAP), pos2(x0 + pw - 42., by + l.1));
                    self.news_box(ui, &pc, &th, area, b, 12.);
                }
            }
        }
        held
    }
}

/// Everyday words people type for a row, beside its name (Settings' search: pfind.rs).
const ALIASES: &[(&str, &str)] = &[
    ("AI karaoke", "karaoke sing vocals instrumental"),
    ("Voice pack", "voice speech speak"),
    ("Mic button", "voice microphone speak"),
    ("Volume slider", "volume slider ruler classic needle loudness"),
    ("Hey NetherFlow", "voice wake word speak"),
    ("Lyrics timing", "lyrics sync timed whisper"),
    ("Lyrics font", "font typeface letters"),
    ("Interface size", "zoom scale font big small"),
    ("Discord status", "discord rich presence"),
    ("Smooth mix", "crossfade fade gapless"),
    ("Background", "wallpaper scene shader pictures video link word"),
    (PLATES, "frosted frost blur glass panel controls behind buttons timeline icons ascii"),
    (FROSTED, "frosted frost blur glass panels menus settings moods sound equalizer library search boxes"),
    ("Glass", "clear smoke frost see-through transparent"),
    ("Theme", "glass skin"),
    (crate::intro::ROW, "intro start startup splash launch logo film video skip"),
    (crate::knobs::ROW, "customise custom personalize personalise your way"),
    ("Romanize lyrics", "language script latin"),
    (crate::place::ROW, "double click drag move resize"),
    // (a parent's rows shown only while it's on: found by it while they're hidden)
    ("Lyrics overlay", "overlay place move see-through transparency faint size animation font next line backing colour color white width wide alignment align centre center left right gap words to come brightness dim text edge outline shadow corners padding exact position across down snap screen monitor display when with netherflow front paused pause between lines hides after never romanised romanized previous second under long turn other scripts two colours letter spacing weight capitals highlight sweep shape strength pop tile full pointer fade frost blur"),
    ("Lyrics colours", "accent to come"),
    ("Island background", "gallery picture video colour color scene brightness"),
    ("Extreme lyrics", "kinetic emoji look music video quality"),
    ("Beat on the screen edges", "edge rim look size glow"),
    ("Instant start", "kept song starts"),
    ("Background quality", "fps performance battery smooth"),
    ("Mood", "colour color dark light"),
    ("Update", "version upgrade what's new changes notes"),
    ("Privacy", "data count"),
    ("Keyboard focus", "keys shortcuts tab"),
    (look::SHAPE, "buttons corners capsule pill round rounded box square edges chips"),
    (crate::screen::WORDS, "line text ring circle badge play it loud netherflow pause hover big"),
    (crate::plays::TAG, "source youtube offline own file saved codec opus aac mp3 flac wav lossless bitrate kbps label badge song name title where from"),
    (crate::spread::ROW, "panel design layout look new old big full page magazine cards queue moods equalizer settings page strip row spacing sound curve look shade under the curve graph height sound page order opens on a theme"),
];

/// The mood menu's moods by name, as its chips have them: Auto, Mood swing, every mood, Custom.
fn mood_names() -> &'static [&'static str] {
    pfind::names(["Auto", moods::SWING_NAME].into_iter().chain(moods::MOODS.iter().map(|m| m.name)).chain(["Custom"]).collect())
}

/// Searching: a long row found by its choices — Background by "lava" — shows only those choices.
pub(crate) fn narrow(rows: &mut [Row], words: &str) {
    for r in rows {
        if let Kind::Seg(ns) = r.kind {
            let keep: Vec<&'static str> = ns.iter().copied().filter(|n| pfind::has(n, words)).collect();
            if ns.len() > 8 && !keep.is_empty() && !pfind::has(&format!("{} {}", r.label, r.note), words) {
                r.kind = Kind::Seg(pfind::names(keep));
            }
        }
    }
}

/// What a row is found by besides its name and note: its section, its choices, its everyday words.
pub(crate) fn hay(r: &Row, section: &str) -> String {
    let names = match r.kind {
        Kind::Seg(ns) | Kind::Ticks(ns) | Kind::Order(ns) => ns.join(" "),
        _ => String::new(),
    };
    let alias = ALIASES.iter().find(|a| a.0 == r.label).map_or("", |a| a.1);
    format!("{section} {names} {alias}")
}

/// Settings' search: the rows `words` find (by name, section, choices, note or everyday words, a slip of a letter
/// aside), each with its section (a new choice: its page in Customize), the best first and Settings' order among equals.
pub(crate) fn found(rows: &[Row], words: &str) -> Vec<(usize, &'static str)> {
    let mut out: Vec<(u32, usize, &'static str)> = Vec::new();
    for (g, rs) in sections(rows) {
        for r in rs {
            let i = rows.iter().position(|x| std::ptr::eq(x, r)).unwrap_or(0);
            let g = crate::knobs::tag(r.label).unwrap_or(g);
            if let Some(sc) = pfind::score(r.label, &hay(r, g), &r.note, words) {
                out.push((sc, i, g));
            }
        }
    }
    out.sort_by_key(|f| std::cmp::Reverse(f.0)); // (stable)
    out.into_iter().map(|(_, i, g)| (i, g)).collect()
}

/// Settings' pages: each one's name and its rows in order — what people change most first, a row in one place only (a
/// name ending in … matches the start of one). A row not listed goes on the page of the row before it, right after it.
/// The user's word, 22 Dec: "rearrange the settings so that they are in a nice order" and "change the setting pages
/// names too cause they are too generic". Nothing the mood menu has is here (Theme, Extreme lyrics, the background).
const GROUPS: &[(&str, &[&str])] = &[
    ("Basics", &["Settings", crate::presets::ROW, crate::knobs::ROW, "Interface size", "Top buttons", look::SHAPE, crate::spread::ROW, crate::intro::ROW, "Cursor", "Agent", "3D race"]),
    ("Home", &["Home", "Daily lines", crate::tiles::ROW, "Folders on the home screen", SEARCH_HOME, "Home-screen widget"]),
    ("Lyrics", &["Lyrics animation", "Lyrics size", "Lyrics alignment"]),
    ("Lyric extras", &["Song parts", "Romanize lyrics", crate::fonts::EMOJI_ROW, "Lyrics on the lock screen", "Lyrics overlay", "Overlay place", "Overlay see-through", "Overlay size", "Overlay animation", "Overlay font", "Overlay next line", "Overlay backing", "Overlay colour"]),
    ("Fonts", &["Lyrics font"]), // (its long list of faces fills a page by itself: never joined to another — joined)
    ("Player", &["Show", "Visualiser", crate::place::ROW, "Timeline", "Volume slider", crate::screen::WORDS, crate::plays::TAG, "Open the player when a song starts"]),
    ("Island", &["Island", "Island look", "Island size", "Island position", "Hold to move"]),
    ("Island style", &["Island beat", "Island cover", "Island glow", "Island background", "Island scene", "Island colour", "Island picture", "Island video", "Island brightness"]),
    ("Beat", &["Beat style", "Beat on the screen edges", "Edge look", "Edge size"]),
    ("Paused", &[crate::paused::ROW, crate::paused::SCREEN, crate::paused::YOURS]),
    ("Controls", &["Hide controls", PLATES, FROSTED, crate::dbl::ROW, "Skip back / forward", "Mic button", "Keyboard focus"]),
    ("Car", &["Drive mode", "In the car", "Play when connected", "Is …", "Forget my cars", "Start by itself in the car", "Android Auto"]),
    ("Playback", &["Autoplay", "Smooth mix", "Instant start", "Kept song starts", "Sound engine"]),
    ("Library", &["Sync", "Sync with…", "Let phones…", "Liked songs offline", "Download music videos", "Imported playlists", crate::takeover::ROW]),
    ("Voice", &["Hey NetherFlow", "Voice pack", "AI karaoke", "Lyrics timing"]),
    ("Discord", &["Discord status", "Listen together requests"]),
    ("Updates", &["Update", "Update notifications", "Privacy"]),
    ("Mood menu", &["Mood", "Theme", "Glass", "Background", "Background quality", "Background beat"]), // (only while searching: search_rows)
];

/// The pages as a panel shows them: one left with a single row joins the page before it (no page with one lonely row).
pub(crate) fn joined<T>(pages: Vec<(&'static str, Vec<T>)>) -> Vec<(&'static str, Vec<T>)> {
    let mut out: Vec<(&'static str, Vec<T>)> = Vec::new();
    for (g, rs) in pages {
        match out.last_mut() {
            Some(last) if rs.len() == 1 && g != "Fonts" && last.0 != YOURS => last.1.extend(rs), // (your pinned ones: theirs alone)
            _ => out.push((g, rs)),
        }
    }
    out
}

/// The rows in their sections (GROUPS), each section's in its order; the empty ones left out.
pub(crate) fn sections(rows: &[Row]) -> Vec<(&'static str, Vec<&Row>)> {
    let hit = |x: &str, l: &str| x.strip_suffix('…').map_or(x == l, |s| l.starts_with(s));
    let (mut g, mut prev) = (GROUPS[0].0, 0f32);
    let at: Vec<(&str, f32)> = rows
        .iter()
        .map(|r| {
            let i = match GROUPS.iter().find_map(|(name, xs)| xs.iter().position(|x| hit(x, r.label)).map(|i| (*name, i as f32))) {
                Some((name, i)) => {
                    g = name;
                    i
                }
                None => prev + 0.01,
            };
            prev = i;
            (g, i)
        })
        .collect();
    GROUPS
        .iter()
        .filter_map(|(name, _)| {
            let mut rs: Vec<(f32, &Row)> = rows.iter().zip(&at).filter(|(_, a)| a.0 == *name).map(|(r, a)| (a.1, r)).collect();
            rs.sort_by(|a, b| a.0.total_cmp(&b.0)); // (a stable sort, as the page's)
            (!rs.is_empty()).then(|| (*name, rs.into_iter().map(|x| x.1).collect()))
        })
        .collect()
}

// Settings your way (Customize › Settings panel: knobs/setpanel.rs): its rows' names here, for label() and the tests.
pub(crate) const ORDER_ROW: &str = "Settings page order";
pub(crate) const LIST_ROW: &str = "Settings pages";
pub(crate) const STRIP_ROW: &str = "Settings page strip";
pub(crate) const OPENS_ROW: &str = "Settings opens on";
pub(crate) const NOTES_ROW: &str = "Settings notes";
pub(crate) const SPACING_ROW: &str = "Settings row spacing";
pub(crate) const FIND_ROW: &str = "Settings find box";
/// Its presses (a row's menu, Show hidden at the foot, Customize's Reset page order): Hide=<row> | page:<page> |
/// custom:<page>, Pin=<row> (again: unpinned), Show hidden=<a chip> | All.
pub(crate) const HIDE: &str = "Hide";
pub(crate) const PIN: &str = "Pin";
pub(crate) const SHOW: &str = "Show hidden";
pub(crate) const REORDER: &str = "Reset page order";
/// The first page, of the rows you pinned; and Settings' third mode, those alone.
pub(crate) const YOURS: &str = "Yours";
/// Settings' pages in the app's order (GROUPS', less the mood menu's: only while searching).
pub(crate) const PAGES: &[&str] = &["Basics", "Home", "Lyrics", "Lyric extras", "Fonts", "Player", "Island", "Island style", "Beat", "Paused", "Controls", "Car", "Playback", "Library", "Voice", "Discord", "Updates"];
pub(crate) const PAGES_TODAY: &str = "Basics | Home | Lyrics | Lyric extras | Fonts | Player | Island | Island style | Beat | Paused | Controls | Car | Playback | Library | Voice | Discord | Updates";

/// A row's menu open in Settings or Customize: the row, its page, where it was pressed.
pub(crate) type RowMenu = (&'static str, String, Pos2);
pub(crate) fn row_menu_id() -> egui::Id {
    egui::Id::unique("setpanel-menu")
}
/// Esc, or Back: a row's menu open closed (true).
pub(crate) fn row_menu_shut(ctx: &egui::Context) -> bool {
    let open = ctx.data(|d| d.get_temp::<RowMenu>(row_menu_id())).is_some();
    ctx.data_mut(|d| d.remove::<RowMenu>(row_menu_id()));
    open
}

#[cfg(test)]
mod setpanel_pages {
    // Settings your way: its page order names every page once, in the app's order (knobs/setpanel.rs)
    #[test]
    fn the_pages_named() {
        let all: Vec<&str> = super::GROUPS.iter().map(|g| g.0).filter(|g| *g != "Mood menu").collect();
        assert_eq!(super::PAGES, &all[..]);
        assert_eq!(super::PAGES_TODAY, all.join(" | "));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // a slider's dot pressed keeps its value, wherever it is; past the line's ends, its ends (the checker's "a click on
    // the dot moves the slider a step": 38 to 40, 16 to 20, 120 to 116 — a press read across the whole box, 23 Dec)
    #[test]
    fn a_sliders_dot_pressed_keeps_its_value() {
        let b = Rect::from_min_size(pos2(1185., 537.), vec2(242., 32.));
        for (from, to, step) in [(16, 120, 2), (30, 100, 5), (1, 6, 1), (0, 90, 5)] {
            for v in (from..=to).step_by(step as usize) {
                assert_eq!(slide_at(b, slide_x(b, (v - from) as f32 / (to - from) as f32), from, to, step), v, "{v} of {from} to {to}");
            }
            assert_eq!((slide_at(b, b.left(), from, to, step), slide_at(b, b.right(), from, to, step)), (from, to));
        }
    }

    #[test]
    fn gothic_is_gone() {
        // (taken out at the user's word, 20 Dec: "remove the gothic background !"; a saved one shows Smoke)
        assert!(bg_named("Gothic").is_none() && !CLEAN.contains(&"Gothic") && !crate::island::SCENES.contains(&"Gothic"));
    }

    #[test]
    fn plasma_is_gone() {
        // (taken out at the user's word, 20 Dec: "remove plasma from the background completely"; a saved one shows Smoke)
        assert!(bg_named("Plasma").is_none() && !crate::island::SCENES.contains(&"Plasma") && crate::gfx::scene("Plasma").is_none());
        assert!(label("Lyrics in the center").is_none());
    }

    #[test]
    fn storm_vortex_hyperbolic_are_gone() {
        // (taken out at the user's word, 22 Dec: "remove storm, vortex, hyperbolic background completely"; a saved one opens Smoke)
        for b in ["Storm", "Vortex", "Hyperbolic", "Fireflies"] {
            assert_eq!(bg_named(b), Some("Smoke"), "{b}");
            assert!(!BACKGROUNDS.contains(&b) && !CLEAN.contains(&b) && !PHONE_PX.iter().any(|p| p.1.contains(&b)), "{b}");
            assert!(!crate::island::SCENES.contains(&b) && crate::gfx::scene(b).is_none(), "{b}");
        }
        assert!(crate::cover::BEATS.contains(&"Vortex"), "the ring's Vortex stays");
    }

    #[test]
    fn rise_horizon_are_gone() {
        // (taken out at the user's word, 23 Dec: "remove the horizon and rise from the backgrounds completely !"; a saved
        // one opens Smoke, the Rise mood and its old names stay)
        for b in ["Rise", "Horizon"] {
            assert_eq!(bg_named(b), Some("Smoke"), "{b}");
            assert!(!BACKGROUNDS.contains(&b) && !CLEAN.contains(&b) && !PHONE_PX.iter().any(|p| p.1.contains(&b)), "{b}");
            assert!(!crate::island::SCENES.contains(&b) && crate::gfx::scene(b).is_none(), "{b}");
        }
        assert!(crate::moods::find("Rise").is_some() && crate::moods::find("Horizon") == crate::moods::find("Rise"));
    }

    fn row(label: &'static str, names: &'static [&'static str], cur: &str, live: bool) -> Row {
        Row { label, kind: Kind::Seg(names), cur: cur.into(), note: String::new(), live, soon: vec![] }
    }

    // the sections: each row in its own at its place; one not listed after the row before it (Sync after Smooth mix, as
    // the page's own 'Sync' misses its 'Sync with…'); the rim's rows after Edge size
    #[test]
    fn rows_go_in_their_sections() {
        let rows = [
            row("Theme", &["NetherFlow", "Stickman"], "NetherFlow", true),
            row("Update", &[], "", false),
            row("Interface size", &["100%"], "100%", true),
            row("Beat on the screen edges", &["Off", "On"], "On", true),
            row("Edge size", &["Small"], "Small", true),
            row("Rim motion", &["Music", "Still"], "Music", true),
            row("Lyrics size", &["Small"], "Small", true),
            row("Autoplay", &["On", "Off"], "On", true),
            row("Smooth mix", &["Off", "On"], "On", true),
            row("Sync", &["Set up"], "", true),
            row("Liked songs offline", &["Off", "On"], "Off", true),
            row("Island", &["On", "Off"], "On", true),
            row("Cursor", &["Glow", "System"], "Glow", true),
            row("Drive mode", &["Start"], "", false),
        ];
        let got: Vec<(&str, Vec<&str>)> = sections(&rows).into_iter().map(|(g, rs)| (g, rs.iter().map(|r| r.label).collect())).collect();
        assert_eq!(
            got,
            [
                ("Basics", vec!["Interface size", "Cursor"]),
                ("Lyrics", vec!["Lyrics size"]),
                ("Island", vec!["Island"]),
                ("Beat", vec!["Beat on the screen edges", "Edge size", "Rim motion"]),
                ("Car", vec!["Drive mode"]),
                ("Playback", vec!["Autoplay", "Smooth mix"]),
                ("Library", vec!["Sync", "Liked songs offline"]),
                ("Updates", vec!["Update"]),
                ("Mood menu", vec!["Theme"]),
            ]
        );
        // (a page left with one row joins the one before it)
        let pages: Vec<(&str, usize)> = joined(sections(&rows)).into_iter().map(|(g, rs)| (g, rs.len())).collect();
        assert_eq!(pages, [("Basics", 4), ("Beat", 4), ("Playback", 2), ("Library", 4)]);
        // (every row of the table has its page by name; no page numbered, none named as the old ones were)
        for r in ROWS.iter().filter(|r| r.0 != "Theme") {
            assert!(GROUPS.iter().any(|g| g.0 != "Mood menu" && g.1.contains(&r.0)), "{} has its page", r.0);
        }
        assert!(GROUPS.iter().all(|g| !g.0.chars().any(|c| c.is_ascii_digit()) && !["Look", "Song page", "This device", "NetherFlow"].contains(&g.0)));
        // (what the mood menu has is not Settings': the user's word, 22 Dec)
        for l in crate::extreme::LABELS.iter().chain(&["Theme", "Mood", "Background", "Background quality", "Background beat"]) {
            assert!(!GROUPS.iter().any(|g| g.0 != "Mood menu" && g.1.contains(l)), "{l} is the mood menu's alone");
        }
        assert!(GROUPS.iter().any(|g| g.0 == "Controls" && g.1.contains(&PLATES)), "the frosted background is Settings' (the user's word, 22 Dec)");
        // (Frosted panels right under it, in Controls, in Classic and Advanced alike: the user's "one more setting below that")
        fn under<'a>(l: &[&'a str]) -> Option<&'a str> {
            l.iter().position(|x| *x == PLATES).and_then(|i| l.get(i + 1).copied())
        }
        assert_eq!(under(GROUPS.iter().find(|g| g.0 == "Controls").unwrap().1), Some(FROSTED));
        assert_eq!(under(&ROWS.iter().map(|r| r.0).collect::<Vec<_>>()), Some(FROSTED));
        assert_eq!(under(CLASSIC), Some(FROSTED));
        let rows = all_rows();
        let controls: Vec<&str> = sections(&rows).into_iter().find(|s| s.0 == "Controls").unwrap().1.iter().map(|r| r.label).collect();
        assert_eq!(under(&controls), Some(FROSTED), "{controls:?}");
        let listed: Vec<&str> = GROUPS.iter().flat_map(|g| g.1.iter().copied()).collect();
        assert!(listed.iter().all(|l| listed.iter().filter(|x| *x == l).count() == 1), "no row in two sections");
    }

    /// Settings' every row as the search sees it with nothing switched on (search_rows): the table's, less the rows
    /// shown only while their parent is on (the overlay's, the island ground's, Kept song starts), and the mood menu's.
    fn all_rows() -> Vec<Row> {
        const HIDDEN: &[&str] = &["Overlay place", "Overlay see-through", "Overlay size", "Overlay animation", "Overlay font", "Overlay next line", "Overlay backing", "Overlay colour", "Island colour", "Island picture", "Island video", "Island scene", "Island brightness", "Kept song starts"];
        let mut v: Vec<Row> = ROWS.iter().filter(|r| !HIDDEN.contains(&r.0)).map(|r| Row { label: r.0, kind: Kind::Seg(r.1), cur: String::new(), note: r.2.to_string(), live: true, soon: vec![] }).collect();
        v.push(row("Extreme lyrics", &["Off", "Music video"], "Off", true));
        v.push(row("Mood", mood_names(), moods::MOOD, true));
        v.push(row("Background", BACKGROUNDS, BACKGROUND, true));
        v.push(row("Background quality", BGQ_ROW, "On", true));
        v.push(row("Background beat", &["Off", "On"], "Off", true));
        // (and Customize's new choices with nothing switched on, last, as the search has them: knobs.rs)
        let knobs = crate::knobs::list().iter().filter(|k| crate::knobs::new(k) && k.door == crate::knobs::Door::Customize && k.when.is_none());
        v.extend(knobs.map(|k| Row { label: k.label, kind: k.kind, cur: k.today.to_string(), note: k.note.to_string(), live: true, soon: vec![] }));
        v
    }

    #[test]
    fn search_finds_every_row_by_its_name() {
        let rows = all_rows();
        for (k, r) in rows.iter().enumerate() {
            let got = found(&rows, &r.label.to_uppercase().to_lowercase());
            assert!(got.iter().any(|f| f.0 == k), "{:?} finds itself", r.label);
        }
    }

    #[test]
    fn search_finds_what_people_type() {
        let rows = all_rows();
        let names = |q: &str| found(&rows, &q.trim().to_lowercase()).into_iter().map(|f| rows[f.0].label).collect::<Vec<_>>();
        for (q, must, first) in [
            ("extreme lyrics", "Extreme lyrics", true),
            ("EXTREME LYRICS", "Extreme lyrics", true),
            ("extrem lyrcs", "Extreme lyrics", true),
            ("lyrics animation", "Lyrics animation", true),
            ("discord", "Discord status", true),
            ("voice", "Voice pack", false),
            ("voice", "Hey NetherFlow", false),
            ("karaoke", "AI karaoke", true),
            ("ai karaoke", "AI karaoke", true),
            ("font", "Lyrics font", false),
            ("crossfade", "Smooth mix", true),
            ("island", "Island", true),
            ("lava", "Background", false),
            ("dark", "Mood", false),
            ("mood", "Mood", true),
            ("blood moon", "Mood", true),
            ("theme", "Theme", true),
            ("redline", "Theme", true),
            ("language", "Romanize lyrics", true),
            ("double click", crate::dbl::ROW, true),
            ("gallery", "Island background", false),
            ("overlay size", "Lyrics overlay", true),
            ("emoji", "Extreme lyrics", false),
            ("lyrics lyrics size", "Lyrics size", false),
            ("dsicord", "Discord status", true),
            ("vocie", "Voice pack", false),
            ("lyrics sync", "Lyrics timing", false),
            ("lyrcis font", "Lyrics font", true),
            ("isalnd", "Island", true),
        ] {
            let got = names(q);
            assert!(got.contains(&must), "{q:?} finds {must}: {got:?}");
            assert!(!first || got[0] == must, "{q:?} shows {must} first: {got:?}");
        }
        assert!(names("zzqqxx").is_empty(), "nothing for nonsense");
    }

    // a new choice shown only while another row is on — the overlay's, with Lyrics overlay Off as the app comes — found by
    // its name all the same, the row to turn on first (the checker's "NOTHING FOUND" for "overlay width", 23 Dec)
    #[test]
    fn search_finds_a_hidden_choice() {
        let rows = all_rows();
        let first = |q: &str| found(&rows, &q.to_lowercase()).first().map(|f| rows[f.0].label);
        for k in crate::knobs::list().iter().filter(|k| crate::knobs::new(k) && k.door == crate::knobs::Door::Customize && k.when.is_some()) {
            assert!(first(k.label).is_some(), "{:?} found while it's hidden", k.label);
            if k.label.starts_with("Overlay ") {
                assert_eq!(first(k.label), Some("Lyrics overlay"), "{:?}", k.label);
            }
        }
        for q in ["overlay width", "overlay words to come", "overlay text edge", "overlay snap", "overlay screen", "overlay between lines", "overlay with netherflow in front", "overlay when paused", "overlay frost", "overlay blur"] {
            assert_eq!(first(q), Some("Lyrics overlay"), "{q:?}");
        }
        // (Overlay frost, hidden with the backing off: "frost" finds it, with the frosted panels)
        assert!(found(&rows, "frost").iter().any(|f| rows[f.0].label == "Lyrics overlay"));
    }

    // Customize: its row in Settings › Basics, in Classic too; its own rows found by their names (the tests' set:Name=…)
    #[test]
    fn customize_is_a_row() {
        assert!(CLASSIC.contains(&crate::knobs::ROW) && GROUPS[0].1.contains(&crate::knobs::ROW));
        for l in [crate::knobs::ROW, "Mood menu", "Sound panel", "Reset all", "Reset lyrics", "Reset overlay lyrics", "Reset frosted background"] {
            assert_eq!(label(l), Some(l));
        }
        assert!(label("Reset everything").is_none());
        // (found by the words people use for it)
        let rows = all_rows();
        let got = found(&rows, "customise");
        assert_eq!(got.first().map(|f| rows[f.0].label), Some(crate::knobs::ROW));
    }

    #[test]
    fn the_rows_are_the_apps() {
        assert_eq!(zoom("125%"), 1.25);
        assert_eq!(zoom("nonsense"), 1.);
        assert!(CLASSIC.iter().all(|c| label(c).is_some()), "every Classic row is a row");
        assert_eq!(ROWS.iter().map(|r| r.0).collect::<std::collections::HashSet<_>>().len(), ROWS.len(), "no row twice");
        assert!(ROWS.iter().all(|r| r.1.len() < 2 || r.1.iter().collect::<std::collections::HashSet<_>>().len() == r.1.len()), "no choice twice in a row");
        let unbuilt: Vec<_> = BACKGROUNDS.iter().filter(|b| crate::gfx::scene(b).is_none()).collect();
        assert!(unbuilt.is_empty(), "every background is built, under the row's own name for it: {unbuilt:?}");
        assert!(!BACKGROUNDS.iter().any(|b| b.starts_with("Moir")) && crate::gfx::scene("Moiré").is_none(), "Moiré taken out, its scene too");
        assert!(BGQ.iter().map(|q| q.name).eq(BGQ_NAMES.iter().copied()), "the quality row's choices are the table's");
        assert_eq!(
            [step_down("Ultra", 39.), step_down("Balanced", 39.), step_down("Balanced", 41.), step_down("Low", 30.), step_down("Low", 1.), step_down("Extreme+", 5.), step_down("Extreme", 41.), step_down("Off", 1.)],
            [Some("High"), Some("Low"), None, None, None, Some("High"), None, None],
            "too slow: a step down, from the sharpest (the app's own pick only: check_speed)"
        );
        // (the built-in graphics' own steps, by the card's time a frame, as measured on a weak one: Extreme+ 172 ms,
        // High 40, Balanced 15, Low 7)
        assert_eq!(
            [step_down_card("Extreme+", 172.), step_down_card("High", 40.), step_down_card("Balanced", 15.), step_down_card("Low", 7.), step_down_card("Low", 99.), step_down_card("Balanced", 8.), step_down_card("Off", 99.)],
            [Some("High"), Some("Balanced"), Some("Low"), None, None, None, None],
            "the built-in graphics: over 11 ms a frame a step down"
        );
        // (slow frames for a long time with On: from the sharpest down, never to Off)
        let mut q = "Extreme+";
        while let Some(n) = step_down(q, 1.).or_else(|| step_down_card(q, 999.)) {
            q = n;
        }
        assert_eq!(q, "Low", "the app steps down to Low and stops: only the user's own Off stills the background");
        assert!(VIS[0] == "Auto" && VIS[1..] == *crate::vis::LOOKS && crate::vis::LOOKS.len() == crate::gfx::LOOKS, "the Visualiser's row: Auto and its looks, a program each");
        assert_eq!(["Ridge", "Orbit", "Mercury", "Galaxy", "", "Veil", "Auto"].map(vis_kept), ["Ether", "Ether", "Ether", "Ether", "Ether", "Veil", "Auto"], "a saved look that's gone shows the default");
    }
}
