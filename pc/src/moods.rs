// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// The moods, as the app has them (index.html's MOODS): the page's colour, the two accents, the ink, and how the backdrop
// moves in it (zoom, swirl, speed, glow).
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Mood {
    pub name: &'static str,
    pub bg: u32,
    pub a: u32,
    pub b: u32,
    pub ink: u32,
    pub fx: [f32; 4],
}

/// Auto picks a song's mood (its cover giving none) among the first 60 alone: every song keeps the mood it had before
/// the nine after them came (from the user's background pictures, each named as its background; the three violet ones
/// share Rise's).
pub const AUTO: usize = 60;

pub const MOODS: [Mood; 73] = [
    Mood { name: "Ember", bg: 0x0b0503, a: 0xff4a1c, b: 0xffb21e, ink: 0xf6ede4, fx: [1., 1., 1., 1.] },
    Mood { name: "Acid", bg: 0x040603, a: 0xd4ff1a, b: 0x18ff9c, ink: 0xeef4e2, fx: [1.3, 1.4, 1.7, 1.4] },
    Mood { name: "Ultra", bg: 0x07040f, a: 0xa066ff, b: 0xff3fb4, ink: 0xf1ebff, fx: [1., 1.1, 1., 1.2] },
    Mood { name: "Glacier", bg: 0x02060b, a: 0x5ce9ff, b: 0x3557ff, ink: 0xe8f5ff, fx: [0.7, 0.8, 0.6, 0.8] },
    Mood { name: "Venom", bg: 0x090306, a: 0xff2357, b: 0x7a1fff, ink: 0xfbe9ef, fx: [1.2, 1.3, 1.2, 1.5] },
    Mood { name: "Bone", bg: 0x0a0908, a: 0xefe6d2, b: 0x9c8a6a, ink: 0xf2efe8, fx: [0.8, 0.7, 0.5, 0.5] },
    Mood { name: "Midnight Drive", bg: 0x03040c, a: 0xff5ea8, b: 0x2b7bff, ink: 0xeef0ff, fx: [1.1, 1., 1.3, 1.2] },
    Mood { name: "Jade", bg: 0x020806, a: 0x00e6a0, b: 0x0b6e4f, ink: 0xe6fff6, fx: [0.9, 0.9, 0.8, 1.] },
    Mood { name: "Solar", bg: 0x0a0700, a: 0xffd23f, b: 0xff7b00, ink: 0xfff7e0, fx: [1., 1.2, 1.1, 1.3] },
    Mood { name: "Rose Quartz", bg: 0x0b0507, a: 0xffa3c4, b: 0xb56cff, ink: 0xfff0f5, fx: [0.8, 0.9, 0.7, 0.9] },
    Mood { name: "Blood Moon", bg: 0x070101, a: 0xff1a1a, b: 0x5a0000, ink: 0xf7e6e6, fx: [1.4, 1.5, 0.9, 1.6] },
    Mood { name: "Deep Sea", bg: 0x010509, a: 0x19c3ff, b: 0x00ffd0, ink: 0xe3f8ff, fx: [0.6, 1.2, 0.5, 1.] },
    Mood { name: "Vapor", bg: 0x06040a, a: 0x7df9ff, b: 0xff71ce, ink: 0xf5edff, fx: [1., 1., 1., 1.1] },
    Mood { name: "Rust", bg: 0x0a0603, a: 0xd8692f, b: 0x6b8f71, ink: 0xf3eadf, fx: [1.1, 0.9, 0.7, 0.8] },
    Mood { name: "Lime Noir", bg: 0x050505, a: 0xb6ff00, b: 0xffffff, ink: 0xf4f4f4, fx: [1.5, 0.6, 1.4, 0.7] },
    Mood { name: "Mono", bg: 0x070707, a: 0xffffff, b: 0x6e6e6e, ink: 0xf2f2f2, fx: [0.9, 1., 0.8, 1.] },
    Mood { name: "Aurora", bg: 0x020610, a: 0x4dff9a, b: 0x9b5cff, ink: 0xeaf6ff, fx: [0.7, 1.6, 0.7, 1.3] },
    Mood { name: "Candy", bg: 0x0a0409, a: 0xff4fd8, b: 0xffe14f, ink: 0xfff0fb, fx: [1.2, 1.2, 1.5, 1.2] },
    Mood { name: "Neon Tokyo", bg: 0x05030c, a: 0xff2fd6, b: 0x00e5ff, ink: 0xf6ecff, fx: [1.1, 1.2, 1.4, 1.4] },
    Mood { name: "Sakura", bg: 0x0c0608, a: 0xffb7d5, b: 0xff6f91, ink: 0xfff2f7, fx: [0.8, 0.9, 0.6, 0.9] },
    Mood { name: "Inferno", bg: 0x0b0200, a: 0xff3d00, b: 0xffcc00, ink: 0xfff1e6, fx: [1.3, 1.5, 1.5, 1.6] },
    Mood { name: "Toxic", bg: 0x030803, a: 0x39ff14, b: 0xc6ff00, ink: 0xeffff0, fx: [1.2, 1.3, 1.2, 1.3] },
    Mood { name: "Arctic", bg: 0x03070b, a: 0xbfefff, b: 0x6ab7ff, ink: 0xf0faff, fx: [0.7, 0.7, 0.5, 0.7] },
    Mood { name: "Royal", bg: 0x06040d, a: 0x7b5cff, b: 0xffd166, ink: 0xf3efff, fx: [0.9, 1., 0.8, 1.1] },
    Mood { name: "Peach", bg: 0x0b0605, a: 0xffab76, b: 0xff6b6b, ink: 0xfff3ec, fx: [0.9, 0.9, 0.8, 0.9] },
    Mood { name: "Matrix", bg: 0x000500, a: 0x00ff66, b: 0x008f39, ink: 0xe6ffee, fx: [1., 0.8, 1.3, 1.1] },
    Mood { name: "Copper", bg: 0x090504, a: 0xe08e45, b: 0xb3541e, ink: 0xf8ece2, fx: [1., 0.9, 0.7, 0.9] },
    Mood { name: "Twilight", bg: 0x04040c, a: 0xf7797d, b: 0x6c5ce7, ink: 0xf2efff, fx: [0.8, 1.1, 0.7, 1.] },
    Mood { name: "Gold Rush", bg: 0x080600, a: 0xffd700, b: 0xc08b00, ink: 0xfffbe6, fx: [1., 1.1, 0.9, 1.4] },
    Mood { name: "Electric Blue", bg: 0x01030b, a: 0x2f6bff, b: 0x00d4ff, ink: 0xeaf2ff, fx: [1.2, 1.2, 1.3, 1.3] },
    Mood { name: "Supernova", bg: 0x070308, a: 0xffe39a, b: 0xff3d7f, ink: 0xfff4ec, fx: [1.2, 1.3, 1.2, 1.5] },
    Mood { name: "Oil Slick", bg: 0x030507, a: 0x14e3c5, b: 0xb54dff, ink: 0xeafffb, fx: [1., 1.5, 0.9, 1.2] },
    Mood { name: "Hologram", bg: 0x06060d, a: 0xc4b5ff, b: 0x8affd6, ink: 0xf4f2ff, fx: [0.9, 1.2, 0.8, 1.1] },
    Mood { name: "Cyberpunk", bg: 0x08070a, a: 0xfcee0a, b: 0x00e8ff, ink: 0xfbfbe8, fx: [1.3, 1.1, 1.5, 1.4] },
    Mood { name: "Eclipse", bg: 0x020203, a: 0xffe1a1, b: 0x3d5cff, ink: 0xf7f3ea, fx: [0.8, 0.8, 0.6, 1.3] },
    Mood { name: "Magma", bg: 0x0a0302, a: 0xff5a1f, b: 0xff1f8e, ink: 0xfff0ea, fx: [1.3, 1.4, 1.3, 1.5] },
    Mood { name: "Tropic", bg: 0x03080a, a: 0xff8a5c, b: 0x2ec4b6, ink: 0xfff4ee, fx: [1., 1.1, 1., 1.1] },
    Mood { name: "Matcha", bg: 0x050805, a: 0xb5e07a, b: 0xf2a7c3, ink: 0xf6fbef, fx: [0.8, 0.9, 0.6, 0.9] },
    Mood { name: "Anaglyph", bg: 0x050506, a: 0xff1f4b, b: 0x00f0ff, ink: 0xf5f5f7, fx: [1.2, 1., 1.3, 1.3] },
    Mood { name: "Fire & Ice", bg: 0x04050a, a: 0xff6a1f, b: 0x2ab8ff, ink: 0xf2f6ff, fx: [1.1, 1.3, 1.1, 1.3] },
    Mood { name: "Rose Gold", bg: 0x0b0607, a: 0xf7b3a7, b: 0xd9a35b, ink: 0xfff3ef, fx: [0.9, 0.9, 0.7, 1.] },
    Mood { name: "Opal", bg: 0x050709, a: 0x9ff7ec, b: 0xffc4a3, ink: 0xf6fffd, fx: [0.8, 1.1, 0.7, 1.] },
    Mood { name: "Crimson Noir", bg: 0x050404, a: 0xff2a2a, b: 0xf2f2f2, ink: 0xf5f1f1, fx: [1.2, 0.8, 1., 1.2] },
    Mood { name: "Amethyst", bg: 0x06030b, a: 0xb36bff, b: 0x5c2bd6, ink: 0xf4ecff, fx: [0.9, 1.2, 0.8, 1.2] },
    Mood { name: "Moonlight", bg: 0x03040a, a: 0xdfe7ff, b: 0x7d8cff, ink: 0xf2f5ff, fx: [0.7, 0.8, 0.5, 0.9] },
    Mood { name: "Rave", bg: 0x050309, a: 0xc6ff00, b: 0x8c1eff, ink: 0xf7ffe6, fx: [1.4, 1.4, 1.6, 1.5] },
    Mood { name: "Lagoon", bg: 0x020809, a: 0x1fe0d0, b: 0xff7a59, ink: 0xe9fffd, fx: [0.9, 1.1, 0.8, 1.1] },
    Mood { name: "Sunset Strip", bg: 0x0a0408, a: 0xff9a3c, b: 0xc2185b, ink: 0xfff1e8, fx: [1., 1.1, 0.9, 1.2] },
    Mood { name: "Lavender Haze", bg: 0x07050b, a: 0xcdb4ff, b: 0xff9ecd, ink: 0xf8f3ff, fx: [0.8, 1., 0.6, 0.9] },
    Mood { name: "Emerald City", bg: 0x010805, a: 0x00d47e, b: 0xe9c46a, ink: 0xecfff6, fx: [1., 1., 0.9, 1.2] },
    Mood { name: "Cobalt", bg: 0x01040b, a: 0x3d7bff, b: 0xe6ecff, ink: 0xeef3ff, fx: [1.1, 0.9, 1., 1.1] },
    Mood { name: "Ruby", bg: 0x0a0205, a: 0xe0115f, b: 0xff8fab, ink: 0xffeef3, fx: [1.1, 1.2, 1., 1.3] },
    Mood { name: "Citrus", bg: 0x080700, a: 0xfff23a, b: 0xff8a00, ink: 0xfffbe3, fx: [1.2, 1.1, 1.3, 1.2] },
    Mood { name: "Mint Chip", bg: 0x040706, a: 0x98ffcc, b: 0x7b4a2a, ink: 0xf0fff7, fx: [0.8, 0.9, 0.7, 0.9] },
    Mood { name: "Thunderstorm", bg: 0x030407, a: 0xffe14d, b: 0x5b6bff, ink: 0xf3f4ff, fx: [1.3, 1.4, 1.4, 1.5] },
    Mood { name: "Desert Night", bg: 0x0a0604, a: 0xe9b872, b: 0xc1440e, ink: 0xfbf1e4, fx: [0.9, 0.8, 0.6, 0.9] },
    Mood { name: "Nebula Pink", bg: 0x07030a, a: 0xff4fa3, b: 0x3dd6ff, ink: 0xfff0f8, fx: [1., 1.3, 0.9, 1.3] },
    Mood { name: "Plasma Core", bg: 0x03020a, a: 0xff00e5, b: 0x00b3ff, ink: 0xfbeeff, fx: [1.3, 1.5, 1.4, 1.6] },
    Mood { name: "Autumn", bg: 0x090402, a: 0xff8c1a, b: 0xa4161a, ink: 0xfff2e5, fx: [1., 1., 0.8, 1.] },
    Mood { name: "Velvet", bg: 0x080206, a: 0xb5179e, b: 0xf72585, ink: 0xffeefa, fx: [0.9, 1.1, 0.8, 1.2] },
    // (the thirteen from the user's background pictures: bg its darkest base, a its main light, b its second colour)
    Mood { name: "GoFlow", bg: 0x141215, a: 0xa020ff, b: 0xff9a5c, ink: 0xfbf0ff, fx: [1., 1.1, 0.9, 1.3] },
    Mood { name: "Afterglow", bg: 0x030208, a: 0x3d62ff, b: 0x0412d0, ink: 0xe9edff, fx: [0.8, 0.8, 1., 1.1] },
    Mood { name: "Tide", bg: 0x0f1219, a: 0x4f86ff, b: 0xdfe6f2, ink: 0xeef3fb, fx: [0.9, 1.1, 0.7, 0.9] },
    Mood { name: "Glyph", bg: 0x050f50, a: 0x3f88f0, b: 0x5abcf6, ink: 0xeaf4ff, fx: [1., 0.9, 0.8, 1.1] },
    Mood { name: "Folds", bg: 0x010103, a: 0x5f3cff, b: 0x9fd6f6, ink: 0xeef1ff, fx: [0.9, 1.4, 0.8, 1.1] },
    Mood { name: "Beams", bg: 0x040404, a: 0xff5ccf, b: 0x9a50e0, ink: 0xffeefa, fx: [1.1, 1.3, 0.9, 1.3] },
    Mood { name: "Flare", bg: 0x000000, a: 0x3f6bff, b: 0x36c5ff, ink: 0xeef3ff, fx: [1.2, 0.7, 1.2, 1.5] },
    Mood { name: "Glass Tiles", bg: 0x0d0d0f, a: 0xb05eec, b: 0x2c2aa8, ink: 0xf4ecff, fx: [1., 0.9, 1.1, 1.1] },
    Mood { name: "Rise", bg: 0x03000a, a: 0xbd4df6, b: 0x5202cb, ink: 0xe2e3ff, fx: [0.9, 0.8, 1., 1.2] },
    Mood { name: "Soul", bg: 0x03050c, a: 0x3d7bff, b: 0x9a8cff, ink: 0xf4f8ff, fx: [1., 1., 1., 1.] },
    Mood { name: "Liquid", bg: 0x02050a, a: 0x3cb2ee, b: 0x0b5a94, ink: 0xe8f6ff, fx: [1., 1., 1., 1.] },
    Mood { name: "Lava", bg: 0x050100, a: 0xff2a00, b: 0xffd000, ink: 0xfff3e0, fx: [1., 1., 1., 1.] },
    Mood { name: "Bloom", bg: 0x02040a, a: 0x8fc2ff, b: 0xffb38a, ink: 0xf4f8ff, fx: [1., 1., 1., 1.] },
];

/// The mood with none picked (the user's word, 29 Dec: "default mood to RISE"; Auto till then).
pub const MOOD: &str = "Rise";
/// The place of the mood kept as `v`: none kept, the default's; Auto, or one that isn't: Ember's, under the song's own.
pub fn kept(v: &str) -> usize {
    find(if v.is_empty() { MOOD } else { v }).unwrap_or(0)
}

/// A mood's place by its name; Wildfire's and Horizon's, as kept from before they were one with Rise (the three looked
/// the same), Rise's; Afterimage's, as it was called, Glass Tiles's; Nobody's and Crossfade's (renamed 19 Dec with their
/// backgrounds), Afterglow's and Beams's; Soul II's (22 Dec), Soul's.
pub fn find(name: &str) -> Option<usize> {
    let name = match name {
        "Wildfire" | "Horizon" => "Rise",
        "Afterimage" => "Glass Tiles",
        "Nobody" => "Afterglow",
        "Crossfade" => "Beams",
        "Soul II" => "Soul",
        n => n,
    };
    MOODS.iter().position(|m| m.name == name)
}

/// The page's hash of a song's name: which mood a song gets while the mood is Auto (and its cover gives none).
pub fn hash(s: &str) -> u32 {
    s.chars().fold(7u32, |h, c| h.wrapping_mul(31).wrapping_add(c.encode_utf16(&mut [0; 2])[0] as u32))
}

/// A mood from a cover's colours (`px`: the cover shrunk to 24 x 24): its characteristic colour — the hue that covers
/// the most of it, weighted by how colourful each part is, read in a perceptual colour space (OKLab), near-black,
/// near-white and specks under 3 % of it left out — lifted to a lightness that reads on the dark page; a second hue far
/// from it that also holds a real share (or the first, darker); a page nearly black with a breath of the first, an ink
/// nearly white with one. The same cover, the same mood, always. None for a grey cover: the song's own mood stays.
pub fn from_cover(px: &[[u8; 3]]) -> Option<Mood> {
    let hues = hues(px);
    let score = |k: usize| hues.iter().find(|h| h.0 == k).map_or(0., |h| h.1);
    let colour = |k: usize| hues.iter().find(|h| h.0 == k).map_or([0.; 3], |h| h.2);
    let first = hues.iter().max_by(|x, y| x.1.total_cmp(&y.1))?.0;
    let far = |k: usize| ((k as i32 - first as i32).rem_euclid(BINS as i32)).min((first as i32 - k as i32).rem_euclid(BINS as i32)) >= 4; // (60 degrees round)
    let second = hues.iter().filter(|h| far(h.0) && h.1 >= 0.05 * score(first)).max_by(|x, y| x.1.total_cmp(&y.1)).map(|h| h.0);
    let a = shade(colour(first), 0.66, 0.84);
    let b = second.map_or_else(|| shade(colour(first), 0.56, 0.56), |k| shade(colour(k), 0.64, 0.84));
    Some(of_colours("Cover", a, b))
}

const BINS: usize = 24; // (15 degrees of hue each)

// (a mood from its highlight and secondary, 0 … 255: a page nearly black with a breath of the first, an ink nearly white
// with one)
fn of_colours(name: &'static str, a: [f32; 3], b: [f32; 3]) -> Mood {
    let hex = |c: [f32; 3]| c.iter().fold(0u32, |h, v| h << 8 | v.round().clamp(0., 255.) as u32);
    Mood { name, bg: hex(a.map(|v| v * 0.045)), a: hex(a), b: hex(b), ink: hex(a.map(|v| 238. + v * 0.07)), fx: [1., 1., 1., 1.] }
}

/// Mood swing's name: listed under Auto, as "Mood swing | every colour".
pub const SWING_NAME: &str = "Mood swing";
/// Mood swing: seconds from one mood to the next — round all of them in about 25 minutes, several in a song.
pub const SWING: f64 = 15.; // (25 till the user's "make the auto mood a little quick then it is perfect", 21 Dec; 20 till their "make the mood swing from 20 seconds to 15 seconds", the same night)

/// Mood swing's order: every mood, so each looks as close as it can to the one before — round the hue wheel by its
/// highlight, then any two stretches swapped round where that brings each nearer its neighbours (2-opt: the biggest
/// jumps first, as their squares count).
pub fn swing_order() -> &'static [usize] {
    static O: std::sync::OnceLock<Vec<usize>> = std::sync::OnceLock::new();
    O.get_or_init(|| {
        let lab: Vec<[[f32; 3]; 4]> = MOODS.iter().map(|m| [m.bg, m.a, m.b, m.ink].map(|c| oklab(rgb(c)))).collect();
        let d = |i: usize, j: usize| (0..4).map(|k| (0..3).map(|c| (lab[i][k][c] - lab[j][k][c]).powi(2)).sum::<f32>()).fold(0., f32::max);
        let mut o: Vec<usize> = (0..MOODS.len()).collect();
        o.sort_by(|&x, &y| lab[x][1][2].atan2(lab[x][1][1]).total_cmp(&lab[y][1][2].atan2(lab[y][1][1])));
        let n = o.len();
        let mut better = true;
        while better {
            better = false;
            for i in 0..n - 1 {
                for j in i + 2..n {
                    let (p, q, r, s) = (o[i], o[i + 1], o[j], o[(j + 1) % n]);
                    if d(p, r) + d(q, s) < d(p, q) + d(r, s) - 1e-9 {
                        o[i + 1..=j].reverse();
                        better = true;
                    }
                }
            }
        }
        o
    })
}

/// Mood swing at `t` (the clock's seconds, so a song's change or the app's start never sends it back): every mood in
/// turn (swing_order), each gliding steadily into the next — its page, accents, ink and backdrop's motion all —, mixed
/// in OKLab, no holds. The user's word, 20 Dec: through all the colours, never the cover's.
pub fn swing(t: f64) -> Mood {
    let o = swing_order();
    let x = (t / SWING).rem_euclid(o.len() as f64);
    let (i, f) = (x as usize % o.len(), x.fract() as f32);
    let (p, q) = (MOODS[o[i]], MOODS[o[(i + 1) % o.len()]]);
    let mix = |a: u32, b: u32| {
        let (a, b) = (oklab(rgb(a)), oklab(rgb(b)));
        linear([0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * f)).iter().fold(0u32, |h, v| {
            let v = v.clamp(0., 1.);
            h << 8 | (255. * if v <= 0.0031308 { 12.92 * v } else { 1.055 * v.powf(1. / 2.4) - 0.055 }).round() as u32
        })
    };
    let fx = [0, 1, 2, 3].map(|k| p.fx[k] + (q.fx[k] - p.fx[k]) * f);
    Mood { name: SWING_NAME, bg: mix(p.bg, q.bg), a: mix(p.a, q.a), b: mix(p.b, q.b), ink: mix(p.ink, q.ink), fx }
}

/// Mood swing's dot in the mood menu: the colours it goes through, in its order.
pub fn swing_dots() -> Vec<u32> {
    swing_order().iter().map(|&k| MOODS[k].a).collect()
}

fn rgb(c: u32) -> [u8; 3] {
    [(c >> 16) as u8, (c >> 8) as u8, c as u8]
}

// (each hue a cover holds a real share of: its bin on the wheel, how much it counts, its colour in OKLab)
fn hues(px: &[[u8; 3]]) -> Vec<(usize, f32, [f32; 3])> {
    let n = px.len().max(1) as f32;
    // (each colourful pixel's place on the hue wheel and how much it counts: its chroma, so a pale wash counts less)
    let mut bins = [(0f32, 0f32, [0f32; 3]); BINS]; // (pixels, weight, weighted OKLab sum)
    for p in px {
        let c = oklab(*p);
        let ch = c[1].hypot(c[2]);
        if c[0] < 0.22 || c[0] > 0.96 || ch < 0.035 {
            continue; // (near-black, near-white, grey)
        }
        let k = ((c[2].atan2(c[1]) / std::f32::consts::TAU + 1.) * BINS as f32) as usize % BINS;
        let w = ch * (1. - (c[0] - 0.7).abs()).max(0.2);
        let b = &mut bins[k];
        (b.0, b.1) = (b.0 + 1., b.1 + w);
        (0..3).for_each(|i| b.2[i] += c[i] * w);
    }
    // (a hue split across two bins is one hue: each bin with its neighbours, a gentle tent)
    let near = |k: usize| [(BINS - 1, 0.5), (0, 1.), (1, 0.5)].map(|(d, f)| (&bins[(k + d) % BINS], f));
    let score = |k: usize| near(k).iter().map(|(b, f)| b.1 * f).sum::<f32>();
    let area = |k: usize| near(k).iter().map(|(b, f)| b.0 * f).sum::<f32>() / n / 2.;
    let colour = |k: usize| {
        let (s, w) = near(k).iter().fold(([0f32; 3], 0f32), |(s, w), (b, f)| ([s[0] + b.2[0] * f, s[1] + b.2[1] * f, s[2] + b.2[2] * f], w + b.1 * f));
        s.map(|v| v / w.max(1e-6))
    };
    let real = |k: usize| area(k) >= 0.03; // (a speck isn't a cover's colour)
    (0..BINS).filter(|&k| real(k)).map(|k| (k, score(k), colour(k))).collect()
}

// (sRGB to OKLab, and back: lightness 0...1, then the two colour axes)
fn oklab(p: [u8; 3]) -> [f32; 3] {
    let [r, g, b] = p.map(|v| {
        let v = v as f32 / 255.;
        if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    });
    let l = (0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b).cbrt();
    let m = (0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b).cbrt();
    let s = (0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b).cbrt();
    [0.2104542553 * l + 0.7936177850 * m - 0.0040720468 * s, 1.9779984951 * l - 2.4285922050 * m + 0.4505937099 * s, 0.0259040371 * l + 0.7827717662 * m - 0.8086757660 * s]
}
fn linear(c: [f32; 3]) -> [f32; 3] {
    let l = (c[0] + 0.3963377774 * c[1] + 0.2158037573 * c[2]).powi(3);
    let m = (c[0] - 0.1055613458 * c[1] - 0.0638541728 * c[2]).powi(3);
    let s = (c[0] - 0.0894841775 * c[1] - 1.2914855480 * c[2]).powi(3);
    [4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s, -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s, -0.0041960863 * l - 0.7034186147 * m + 1.7076147010 * s]
}
// (an OKLab colour at a lightness between lo and hi, its hue kept and its chroma as full as the screen can show: 0...255)
fn shade(c: [f32; 3], lo: f32, hi: f32) -> [f32; 3] {
    let l = c[0].clamp(lo, hi);
    let mut k = 1.;
    loop {
        let rgb = linear([l, c[1] * k, c[2] * k]);
        if rgb.iter().all(|v| (-0.0005..=1.0005).contains(v)) || k < 0.02 {
            return rgb.map(|v| {
                let v = v.clamp(0., 1.);
                255. * if v <= 0.0031308 { 12.92 * v } else { 1.055 * v.powf(1. / 2.4) - 0.055 }
            });
        }
        k *= 0.96;
    }
}

/// The Custom mood (the page's customPal): your three colours — lyric text (ink), highlight (a), secondary (b) —, the
/// page a deep shade of the highlight, as a cover's is; a lyric text or highlight too dark to read on it shown lighter.
pub fn custom(ink: u32, a: u32, b: u32) -> Mood {
    let a = lift(a, 0.16);
    let top = [a >> 16 & 255, a >> 8 & 255, a & 255].map(|v| v as f64);
    let mx = top[0].max(top[1]).max(top[2]).max(1.);
    Mood { name: "Custom", bg: top.iter().fold(0, |h, v| h << 8 | (v / mx * 255. * 0.045).round() as u32), a, b, ink: lift(ink, 0.5), fx: [1., 1., 1., 1.] }
}

// (the page's ccLift: toward white in small steps till WCAG's luminance reaches `min` — on the near-black page lyric
// text of .5 reads at 10:1 or more, a highlight of .16 at 4:1 —, the hue kept)
fn lift(c: u32, min: f64) -> u32 {
    let c = [c >> 16 & 255, c >> 8 & 255, c & 255].map(|v| v as f64 / 255.);
    let lin = |v: f64| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
    let mut t = 0.;
    while t < 1. {
        let m = c.map(|v| v + (1. - v) * t);
        if 0.2126 * lin(m[0]) + 0.7152 * lin(m[1]) + 0.0722 * lin(m[2]) >= min {
            return m.iter().fold(0, |h, v| h << 8 | (v * 255.).round() as u32);
        }
        t += 0.04;
    }
    0xffffff
}

/// "#rrggbb" as 0xRRGGBB.
pub fn hex_of(s: &str) -> Option<u32> {
    u32::from_str_radix(s.strip_prefix('#').filter(|h| h.len() == 6)?, 16).ok()
}

pub const YOURS: [&str; 3] = ["Lyric text", "Highlight", "Secondary"];

impl crate::App {
    // your three colours (ink, a, b) and what Reset brings back, as kept (netherflow.customcolors, the page's
    // { ink, a, b, base }); none kept: the colours on screen
    fn custom_cols(&self) -> ([u32; 3], [u32; 3]) {
        let v: serde_json::Value = serde_json::from_str(&self.store.get("netherflow.customcolors")).unwrap_or_default();
        let three = |o: &serde_json::Value| Some([hex_of(o["ink"].as_str()?)?, hex_of(o["a"].as_str()?)?, hex_of(o["b"].as_str()?)?]);
        let m = self.mood_now();
        (three(&v).unwrap_or([m.ink, m.a, m.b]), three(&v["base"]).unwrap_or([m.ink, m.a, m.b]))
    }

    fn custom_keep(&mut self, (c, base): ([u32; 3], [u32; 3])) {
        let o = |c: [u32; 3]| serde_json::json!({ "ink": format!("#{:06x}", c[0]), "a": format!("#{:06x}", c[1]), "b": format!("#{:06x}", c[2]) });
        let mut v = o(c);
        v["base"] = o(base);
        self.store.set("netherflow.customcolors", v.to_string());
    }

    /// The Custom mood's colours (screen.rs puts them on while it's the mood).
    pub fn custom_mood(&self) -> Mood {
        let ([ink, a, b], _) = self.custom_cols();
        custom(ink, a, b)
    }

    /// Custom picked (its chip in the mood menu): your colours — the first time the ones on screen —, and what Reset
    /// brings back: the colours on screen as it was picked.
    pub fn custom_on(&mut self) {
        if self.mood_pref() != "Custom" {
            let (c, _) = self.custom_cols();
            let m = self.mood_now();
            self.custom_keep((c, [m.ink, m.a, m.b]));
        }
        self.store.set("netherflow.mood", "Custom");
    }

    /// Your colours' row, while Custom is the mood: its three buttons, each with a dot of its colour, and Reset.
    pub fn custom_row(&self) -> crate::settings::Row {
        let (c, _) = self.custom_cols();
        let p = custom(c[0], c[1], c[2]);
        let lit: Vec<&str> = [(p.ink != c[0], "lyric text"), (p.a != c[1], "highlight")].into_iter().filter(|x| x.0).map(|x| x.1).collect();
        let note = format!(
            "Highlight: the sung word and buttons | Secondary: the background.{}",
            if lit.is_empty() { String::new() } else { format!(" Your {} {} lighter, to stay readable.", lit.join(" and "), if lit.len() > 1 { "are" } else { "is" }) }
        );
        crate::settings::Row { label: "Your colours", kind: crate::settings::Kind::Seg(&["Lyric text", "Highlight", "Secondary", "Reset"]), cur: String::new(), note, live: true, soon: vec![] }
    }

    /// The dot on one of Your colours' buttons: the colour as you picked it.
    pub fn custom_dot(&self, name: &str) -> Option<eframe::egui::Color32> {
        YOURS.iter().position(|n| *n == name).map(|k| crate::ui::rgb(self.custom_cols().0[k]))
    }

    /// Your colours' buttons: one opens the app's own picker (picker.rs; "Highlight=#rrggbb" sets one at once, as it
    /// would); Reset: back to the colours as Custom was picked.
    pub fn custom_set(&mut self, v: &str) {
        let (mut c, base) = self.custom_cols();
        match v.split_once('=') {
            Some((n, h)) => match (YOURS.iter().position(|x| *x == n), hex_of(h)) {
                (Some(k), Some(x)) => c[k] = x,
                _ => return,
            },
            None if v == "Reset" => c = base,
            None => {
                let Some(k) = YOURS.iter().position(|x| *x == v) else { return };
                // (the app's own picker: picker.rs)
                return self.pick_colour("Your colours", c[k], move |x| crate::Msg::Edges(crate::edges::Msg::Yours(k, x)));
            }
        }
        self.custom_keep((c, base));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_covers_colours_and_a_names_mood() {
        // (the page's own sums; a sign outside the first 65 536 counts by the first half of its pair, as there)
        assert_eq!(hash(""), 7);
        assert_eq!(hash("a"), 7 * 31 + 97);
        assert_eq!(hash("ab"), (7 * 31 + 97) * 31 + 98);
        assert_eq!(hash("\u{1F319}"), 7 * 31 + 0xD83C);
        // a grey cover gives none; a red one with some blue: red first, blue second, the page dark, the ink light
        assert_eq!(from_cover(&[[90, 90, 90]; 400]), None);
        let ch = |c: u32| [c >> 16 & 255, c >> 8 & 255, c & 255];
        let mut px = [[200u8, 20, 10]; 400];
        px[..50].fill([10, 30, 120]);
        let m = from_cover(&px).unwrap();
        let (a, b) = (ch(m.a), ch(m.b));
        assert!(a[0] > 200 && a[1] < 120 && b[2] > 200 && b[0] < 120, "{:06x} {:06x}", m.a, m.b);
        assert_eq!(m.name, "Cover");
        // one colour alone: the second is the first, darker
        let m = from_cover(&[[0, 100, 200]; 400]).unwrap();
        let (a, b) = (ch(m.a), ch(m.b));
        assert!(b[2] < a[2] && b[2] > b[0] && b[2] > b[1], "{:06x} {:06x}", m.a, m.b);
        // a speck of vivid red on a blue cover is no part of its mood; nor are black and white, however much of them
        let mut px = [[0u8, 0, 0]; 576];
        px[..120].fill([40, 70, 160]);
        px[120..240].fill([250, 250, 250]);
        px[240..246].fill([255, 0, 0]);
        let m = from_cover(&px).unwrap();
        assert!(ch(m.a)[2] > ch(m.a)[0] + 60 && m.b != 0xff0000, "{:06x} {:06x}", m.a, m.b);
        // a big muted area beats a small vivid patch: the cover's own colour, not its loudest pixel
        let mut px = [[150u8, 110, 60]; 576];
        px[..25].fill([0, 255, 80]);
        assert!(ch(from_cover(&px).unwrap().a)[0] > ch(from_cover(&px).unwrap().a)[1]);
        // every cover's mood reads: the highlight 4:1 and the ink 10:1 on its page, the same cover the same mood
        let lum = |c: u32| ch(c).iter().zip([0.2126, 0.7152, 0.0722]).map(|(v, w)| { let v = *v as f64 / 255.; w * if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) } }).sum::<f64>();
        let on = |c: u32, bg: u32| (lum(c) + 0.05) / (lum(bg) + 0.05);
        let mut x = 0x9e3779b97f4a7c15u64;
        for _ in 0..3000 {
            let base = [x as u8, (x >> 8) as u8, (x >> 16) as u8];
            let px: Vec<[u8; 3]> = (0..576).map(|i| { x ^= x << 13; x ^= x >> 7; x ^= x << 17; if i % 3 == 0 { [x as u8, (x >> 8) as u8, (x >> 16) as u8] } else { base } }).collect();
            let Some(m) = from_cover(&px) else { continue };
            assert_eq!(from_cover(&px), Some(m));
            assert!(on(m.a, m.bg) >= 4. && on(m.b, m.bg) >= 3. && on(m.ink, m.bg) >= 10., "{:06x} {:06x} on {:06x}", m.a, m.b, m.bg);
        }
    }

    #[test]
    fn every_mood_reads_and_has_its_own_name() {
        let lum = |c: u32| [16, 8, 0].iter().zip([0.2126, 0.7152, 0.0722]).map(|(s, w)| { let v = (c >> s & 255) as f64 / 255.; w * if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) } }).sum::<f64>();
        let on = |c: u32, bg: u32| (lum(c) + 0.05) / (lum(bg) + 0.05);
        let names: std::collections::HashSet<_> = MOODS.iter().map(|m| m.name).chain(["Auto", "Custom", "Cover", SWING_NAME]).collect();
        assert_eq!(names.len(), MOODS.len() + 4, "no mood's name twice (nor Auto's, Custom's, Cover's or Mood swing's)");
        for m in MOODS {
            assert!(on(m.ink, m.bg) >= 7. && on(m.a, m.bg) >= 3., "{}: its words or highlight hard to read on its page", m.name);
        }
        // (Auto's choice stays among the first 60: the same song, the same mood as before)
        assert_eq!((MOODS[0].name, MOODS[AUTO - 1].name, MOODS[AUTO].name), ("Ember", "Velvet", "GoFlow"));
        // (one violet mood: Wildfire and Horizon kept from before are Rise)
        assert!(find("Rise").is_some() && [find("Wildfire"), find("Horizon")] == [find("Rise"); 2] && find("Afterimage") == find("Glass Tiles"));
        assert!(find("Nobody").is_some() && find("Nobody") == find("Afterglow") && find("Crossfade") == find("Beams"));
        assert_eq!((find("Ember"), find("Auto"), find("")), (Some(0), None, None));
        assert_eq!((MOODS[kept("")].name, kept("Auto"), MOODS[kept("Tide")].name), ("Rise", 0, "Tide"));
    }

    #[test]
    fn mood_swing_goes_through_every_colour() {
        // (how far apart two colours look: OKLab's distance — the screen's smallest step, one level a channel, none: near
        // black it measures big, unseen)
        let d = |x: u32, y: u32| {
            let (p, q) = (oklab(rgb(x)), oklab(rgb(y)));
            let step = rgb(x).iter().zip(rgb(y)).all(|(a, b)| a.abs_diff(b) <= 1);
            if step { 0. } else { (0..3).map(|k| (p[k] - q[k]).powi(2)).sum::<f32>().sqrt() }
        };
        let far = |m: Mood, n: Mood| d(m.bg, n.bg).max(d(m.a, n.a)).max(d(m.b, n.b)).max(d(m.ink, n.ink));
        let (o, lap) = (swing_order(), SWING * MOODS.len() as f64);
        // (every mood once, each one of them exactly as it looks picked when the swing reaches it)
        assert_eq!(o.iter().collect::<std::collections::HashSet<_>>().len(), MOODS.len());
        for (i, &k) in o.iter().enumerate() {
            let (m, s) = (MOODS[k], swing(i as f64 * SWING));
            assert_eq!((s.bg, s.a, s.b, s.ink, s.fx), (m.bg, m.a, m.b, m.ink, m.fx), "{}", m.name);
        }
        let (start, mut most) = (1.8e9, 0f32);
        for s in 0..lap as usize {
            let t = start + s as f64;
            // (a second apart: nearly the same — under OKLab's just-noticeable step; a minute apart: clearly another)
            most = most.max(far(swing(t), swing(t + 1.)));
            assert!(far(swing(t), swing(t + 60.)) > 0.04, "hardly a change in a minute at {s} s");
        }
        assert!(most < 0.4 / SWING as f32, "a second's change too big: {most}"); // (OKLab's just-noticeable step at 20 s a mood; as much more as the swing is quicker — the user's 15 s)
        // (a 3-minute song passes several moods; the loop comes round; the clock alone, no song in it)
        assert!(180. / SWING >= 5.);
        assert_eq!(swing(start + 7.), swing(start + 7. + lap));
        assert_eq!(swing(start + 7.), swing(start + 7.));
    }

    #[test]
    fn your_own_colours_stay_readable() {
        // (colours that read as they are: kept; the page a deep shade of the highlight)
        let m = custom(0xffffff, 0xff0000, 0x0000ff);
        assert_eq!((m.ink, m.a, m.b, m.bg, m.name), (0xffffff, 0xff0000, 0x0000ff, 0x0b0000, "Custom"));
        // (too dark to read: shown lighter, toward white, the hue kept — the page's sums)
        let m = custom(0x202020, 0x400000, 0x00ff00);
        let lum = |c: u32| [16, 8, 0].iter().zip([0.2126, 0.7152, 0.0722]).map(|(s, w)| { let v = (c >> s & 255) as f64 / 255.; w * if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) } }).sum::<f64>();
        assert!(lum(m.ink) >= 0.5 && lum(m.a) >= 0.16 && m.b == 0x00ff00, "{:06x} {:06x}", m.ink, m.a);
        assert!(m.ink >> 16 == m.ink & 255 && m.a >> 16 & 255 > m.a & 255 && m.a >> 8 & 255 == m.a & 255, "{:06x} {:06x}", m.ink, m.a);
        assert_eq!(hex_of("#1a2B3c"), Some(0x1a2b3c));
        assert_eq!((hex_of("1a2b3c"), hex_of("#1a2b3")), (None, None));
    }
}
