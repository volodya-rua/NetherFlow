// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
//! The Visualiser (Settings › Show › Visualiser): the whole screen moving with the music — drawn in the backdrop's place
//! by gfx (wgsl/vis.wgsl), every frame over the last. Here: what it's given of the music (the page's visFrame) — the
//! spectrum in 64 bands, each against its own level of the last couple of seconds (a loud song would fill everything),
//! quick to rise and slower to fall — and which look is showing.

use crate::cover::{band_hz, ease};
use crate::gfx::BANDS;

pub const LOOKS: &[&str] = &["Fold", "Mirror", "Ether", "Spiral", "Portal", "Lace", "Veil", "Nova"];
pub const NOTE: &str = "Auto: a new look each song. Tap the visualiser for the next.";

pub struct Vis {
    bands: [f32; BANDS],
    avg: [f32; BANDS],
    /// Its clock: livelier as the music is.
    pub t: f32,
    /// How fast it runs: 1, less while a pause stops it (paused.rs).
    pub k: f32,
    /// The look showing (a place in LOOKS).
    pub now: usize,
    song: Option<String>,
}

/// A frame of the music for the looks: the bands as a row of pixels, and the low, middle and top of them.
pub struct Heard {
    pub row: [u8; BANDS],
    pub bass: f32,
    pub mid: f32,
    pub high: f32,
}

impl Vis {
    pub fn new() -> Self {
        Self { bands: [0.; BANDS], avg: [0.; BANDS], t: 0., k: 1., now: 0, song: None }
    }

    /// The look for this frame: the one picked, or (Auto) a new one with each song.
    pub fn look(&mut self, pick: &str, song: Option<&str>) -> usize {
        if let Some(k) = LOOKS.iter().position(|l| *l == pick) {
            self.now = k;
        } else if self.song.as_deref() != song {
            self.song = song.map(str::to_string);
            if song.is_some() {
                self.now = (self.now + 1) % LOOKS.len();
            }
        }
        self.now
    }

    /// A frame's hearing, from the spectrum (512 bytes, 0 – 24 kHz; none: silence, the bands falling back).
    pub fn hear(&mut self, live: Option<&[u8; 512]>, dt: f32, paused: bool) -> Heard {
        let per_hz = 512. / 24000.;
        let mut row = [0u8; BANDS];
        for i in 0..BANDS {
            let a = (band_hz(i) * per_hz) as usize;
            let b = ((band_hz(i + 1) * per_hz).ceil() as usize).max(a + 1).min(512);
            // (as loud as it is — the top a little lifted: it's quieter — and how much more than lately: the hits)
            let l = live.map_or(0., |f| {
                let m = f[a.min(511)..b].iter().copied().max().unwrap_or(0);
                ((m as f32 / 255. - 0.35 + i as f32 / BANDS as f32 * 0.14) / 0.6).clamp(0., 1.)
            });
            self.avg[i] += (l - self.avg[i]) * ease(0.01, dt);
            let x = (l * 0.45 + (l - self.avg[i]) * 2.2).clamp(0., 1.);
            self.bands[i] += (x - self.bands[i]) * ease(if x > self.bands[i] { 0.6 } else { 0.16 }, dt);
            row[i] = (self.bands[i] * 255.) as u8;
        }
        let band = |a: usize, b: usize| self.bands[a..b].iter().sum::<f32>() / (b - a) as f32;
        let (bass, mid, high) = (band(0, 14), band(18, 42), band(44, 64));
        self.t += dt * self.k * if paused { 0.15 } else { 0.45 + bass * 0.8 + mid * 0.5 };
        Heard { row, bass, mid, high }
    }
}

/// A frame's pace, for the looks: its length in sixtieths of a second (a stall taken as 4 at most: slowed, never a
/// leap). The same at 30 Hz as at 144.
pub fn pace(dt: f32) -> f32 {
    (dt * 60.).clamp(0., 4.)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_looks_move_at_one_pace_at_any_rate() {
        // Fold's fade (.972 a frame at 60 Hz, done as much as the frame is long: per() in vis.wgsl) over a second at 30, 60,
        // 120 and 144 frames a second: the same dimming, and the frame's length as it is
        for hz in [30., 60., 120., 144.] {
            let (mut left, mut sum) = (1f64, 0f32);
            for _ in 0..hz as usize {
                let f = pace(1. / hz);
                assert!((f - 60. / hz).abs() < 1e-4, "{hz} Hz: {f}");
                left *= 0.972f64.powf(f as f64);
                sum += f;
            }
            assert!((sum - 60.).abs() < 1e-2 && (left - 0.972f64.powi(60)).abs() < 1e-4, "{hz} Hz: {sum} {left}");
        }
        assert_eq!((pace(0.), pace(1.)), (0., 4.), "a stall slows it, never a leap");
    }

    #[test]
    fn the_looks_take_turns_and_the_bands_follow_the_music() {
        // Auto: the next look with each new song, the same one while it plays; a look picked stays
        let mut v = Vis::new();
        assert_eq!((v.look("", Some("a")), v.look("", Some("a")), v.look("", Some("b")), v.look("", None)), (1, 1, 2, 2));
        assert_eq!((v.look("Veil", Some("c")), v.look("Veil", Some("d")), v.look("", Some("d"))), (6, 6, 7));
        // a hit in the bass lifts the low bands far over the quiet top; held, it settles lower (it's the usual now);
        // silence lets it fall away, and the clock goes on, slower when paused
        let mut f = [0u8; 512];
        f[..12].fill(240);
        for _ in 0..6 {
            v.hear(Some(&f), 1. / 60., false);
        }
        let hit = v.hear(Some(&f), 1. / 60., false);
        assert!(hit.bass > 0.6 && hit.high < 0.01 && hit.row[2] > 150, "{} {} {}", hit.bass, hit.high, hit.row[2]);
        for _ in 0..600 {
            v.hear(Some(&f), 1. / 60., false);
        }
        let held = v.hear(Some(&f), 1. / 60., false);
        assert!(held.bass < hit.bass * 0.8 && held.bass > 0.2, "{} {}", held.bass, hit.bass);
        let t = v.t;
        for _ in 0..120 {
            v.hear(None, 1. / 60., true);
        }
        assert!(v.hear(None, 1. / 60., true).bass < 0.01 && ((v.t - t) - 121. / 60. * 0.15).abs() < 0.01);
    }
}
