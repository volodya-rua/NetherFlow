// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// A song file's own words: its name, artist, album, length and cover, read from its tags (symphonia: MP3, M4A, FLAC,
// OGG, WAV). A file that says nothing is named by its file's name — "Artist - Title" split at the dash.
use crate::model::Track;
use std::path::{Path, PathBuf};
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::{MetadataOptions, MetadataRevision, StandardTagKey};
use symphonia::core::probe::Hint;

pub const KINDS: &[&str] = &["mp3", "m4a", "aac", "flac", "ogg", "oga", "opus", "wav", "webm", "mp4"];

#[derive(Default)]
pub struct Tags {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub genre: String, // (its style, as the file says: eq.rs's By style)
    pub dur: f64,
    pub cover: Option<Vec<u8>>,
}

fn take(out: &mut Tags, rev: &MetadataRevision) {
    for t in rev.tags() {
        let v = t.value.to_string();
        let v = v.trim();
        if v.is_empty() {
            continue;
        }
        match t.std_key {
            Some(StandardTagKey::TrackTitle) => out.title = v.into(),
            Some(StandardTagKey::Artist) => out.artist = v.into(),
            Some(StandardTagKey::Album) => out.album = v.into(),
            Some(StandardTagKey::Genre) => out.genre = v.into(),
            _ => {}
        }
    }
    if out.cover.is_none() {
        out.cover = rev.visuals().first().map(|v| v.data.to_vec());
    }
}

/// Song files as the app's songs, in their order, read a few at once: a folder of thousands is seconds of reading.
pub fn tracks(files: &[PathBuf]) -> Vec<Track> {
    let one = |f: &PathBuf| {
        let (g, src) = (read(f), f.to_string_lossy().into_owned());
        Track { id: format!("file:{src}"), title: g.title, artist: g.artist, album: g.album, src, dur: g.dur, ..Default::default() }
    };
    let n = std::thread::available_parallelism().map_or(4, |n| n.get()).min(8);
    std::thread::scope(|s| {
        let parts: Vec<_> = files.chunks(files.len().div_ceil(n).max(1)).map(|c| s.spawn(move || c.iter().map(one).collect::<Vec<_>>())).collect();
        parts.into_iter().flat_map(|p| p.join().unwrap_or_default()).collect()
    })
}

fn open(path: &Path) -> Option<symphonia::core::probe::ProbeResult> {
    let mut hint = Hint::new();
    if let Some(e) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(e);
    }
    let mss = MediaSourceStream::new(Box::new(std::fs::File::open(path).ok()?), Default::default());
    symphonia::default::get_probe().format(&hint, mss, &FormatOptions::default(), &MetadataOptions::default()).ok()
}

/// What a song file's sound is, as the file itself says: its kind ("" one not known), whether nothing of the recording is
/// left out, its bits and rate, and — of one that leaves some out — its kilobits a second (0: not known).
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Sound {
    pub kind: &'static str,
    pub full: bool,
    pub bits: u32,
    pub rate: u32,
    pub kbps: u64,
}

/// A song file's sound (`dur`: how long it is, where the file doesn't say). None: no such file.
pub fn sound(path: &Path, mut dur: f64) -> Option<Sound> {
    use symphonia::core::codecs::*;
    let mut size = std::fs::metadata(path).ok()?.len();
    let mut s = Sound::default();
    let alone; // (the sound alone, no video with it: the file's size is its)
    let mut head = Vec::new();
    std::io::Read::read_to_end(&mut std::io::Read::take(std::fs::File::open(path).ok()?, 1 << 16), &mut head).ok()?;
    // (a WebM, as saved songs are: symphonia knows none, and asked would take a chance mark in its sound for another kind's)
    let webm = head.starts_with(b"\x1a\x45\xdf\xa3");
    if let Some(mut p) = Some(path).filter(|_| !webm).and_then(open) {
        let l = p.format.tracks();
        alone = l.len() == 1;
        if let Some(c) = l.iter().map(|t| &t.codec_params).find(|c| c.codec != CODEC_TYPE_NULL) {
            (s.kind, s.full) = match c.codec {
                CODEC_TYPE_FLAC => ("FLAC", true),
                CODEC_TYPE_ALAC => ("ALAC", true),
                CODEC_TYPE_PCM_U8 | CODEC_TYPE_PCM_S16LE | CODEC_TYPE_PCM_S24LE | CODEC_TYPE_PCM_S32LE | CODEC_TYPE_PCM_F32LE | CODEC_TYPE_PCM_F64LE => ("WAV", true),
                CODEC_TYPE_MP3 => ("MP3", false),
                CODEC_TYPE_AAC => ("AAC", false),
                CODEC_TYPE_OPUS => ("Opus", false),
                CODEC_TYPE_VORBIS => ("Vorbis", false),
                _ => ("", false),
            };
            (s.bits, s.rate) = (c.bits_per_sample.unwrap_or(0), c.sample_rate.unwrap_or(0));
            if let (Some(n), Some(tb)) = (c.n_frames, c.time_base) {
                let t = tb.calc_time(n);
                dur = t.seconds as f64 + t.frac;
            }
            // (ALAC's own words on it: ALACSpecificConfig)
            if let Some(x) = c.extra_data.as_ref().filter(|x| c.codec == CODEC_TYPE_ALAC && x.len() >= 24) {
                (s.bits, s.rate) = (x[5] as u32, u32::from_be_bytes([x[20], x[21], x[22], x[23]]));
            }
        }
        // (its cover isn't its sound)
        let pics = |r: Option<&MetadataRevision>| r.map_or(0, |r| r.visuals().iter().map(|v| v.data.len() as u64).sum());
        let pics = pics(p.metadata.get().as_ref().and_then(|m| m.current())) + pics(p.format.metadata().current());
        size = size.saturating_sub(if matches!(s.kind, "Opus" | "Vorbis") { pics * 4 / 3 } else { pics }); // (an Ogg's: written as letters)
    } else {
        // (a WebM says its sound's kind near its start)
        let has = |w: &str| head.windows(w.len()).any(|x| x == w.as_bytes());
        s.kind = if has("A_OPUS") { "Opus" } else if has("A_VORBIS") { "Vorbis" } else { "" };
        alone = !has("V_VP") && !has("V_AV1");
    }
    if !s.full && !s.kind.is_empty() && alone && dur > 1. {
        let k = size as f64 * 8. / dur / 1000.;
        let usual = [32., 48., 64., 96., 128., 160., 192., 224., 256., 320.].into_iter().find(|n| s.kind == "MP3" && (k / n - 1f64).abs() < 0.015); // (an MP3's own words are in it too)
        s.kbps = usual.unwrap_or(k).round() as u64;
    }
    Some(s)
}

pub fn read(path: &Path) -> Tags {
    let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let (a, t) = stem.split_once(" - ").map_or(("", stem.as_str()), |(a, b)| (a.trim(), b.trim()));
    let mut out = Tags { title: t.into(), artist: a.into(), ..Default::default() };
    let Some(mut p) = open(path) else { return out };
    if let Some(tr) = p.format.default_track() {
        if let (Some(n), Some(tb)) = (tr.codec_params.n_frames, tr.codec_params.time_base) {
            let t = tb.calc_time(n);
            out.dur = t.seconds as f64 + t.frac;
        }
    }
    // (what came before the sound — an MP3's ID3 — then the file's own, which wins)
    if let Some(m) = p.metadata.get() {
        if let Some(rev) = m.current() {
            take(&mut out, rev);
        }
    }
    if let Some(rev) = p.format.metadata().current() {
        take(&mut out, rev);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{sound, Sound};

    // what a file says of its sound: a WAV and a FLAC made here, their first words alone; and — NETHERFLOW_TAG_FILES, a
    // folder of real ones, each named by what it's to say ("FLAC 24 96000 0.flac") — every other kind
    #[test]
    fn a_file_says_what_its_sound_is() {
        let dir = std::env::temp_dir().join(format!("netherflow-tags-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (bits, rate, ch) = (24u16, 96000u32, 2u16);
        let mut w = b"RIFF\0\0\0\0WAVEfmt ".to_vec();
        w.extend(16u32.to_le_bytes());
        w.extend([1u16, ch].iter().flat_map(|x| x.to_le_bytes()));
        w.extend([rate, rate * 6].iter().flat_map(|x| x.to_le_bytes()));
        w.extend([6u16, bits].iter().flat_map(|x| x.to_le_bytes()));
        w.extend(b"data");
        w.extend(6000u32.to_le_bytes());
        w.extend([0; 6000]);
        let n = w.len() as u32 - 8;
        w[4..8].copy_from_slice(&n.to_le_bytes());
        // (FLAC's STREAMINFO: 20 bits of its rate, 3 of its channels less one, 5 of its bits less one, 36 of its length)
        let mut f = b"fLaC\x80\0\0\x22\x10\0\x10\0\0\0\0\0\0\0".to_vec();
        f.extend((44100u64 << 44 | 1 << 41 | 15 << 36 | 441000).to_be_bytes());
        f.extend([0; 16]);
        f.extend(b"\xff\xf8\xc9\x18\0\xc2\0\0\0\0\0\0\xb8\xee"); // (its first frame, silent)
        for (name, b, want) in [("a.wav", &w, ("WAV", 24, 96000)), ("b.flac", &f, ("FLAC", 16, 44100))] {
            let at = dir.join(name);
            std::fs::write(&at, b).unwrap();
            assert_eq!(sound(&at, 0.), Some(Sound { kind: want.0, full: true, bits: want.1, rate: want.2, kbps: 0 }), "{name}");
        }
        // (a WebM whose sound looks like AAC's frames, by chance)
        let aac = [0xff, 0xf1, 0x50, 0x80, 2, 0x1f, 0xfc, 0, 0, 0, 0, 0, 0, 0, 0, 0u8].repeat(10_000);
        std::fs::write(dir.join("c.webm"), [b"\x1a\x45\xdf\xa3 webm A_OPUS".as_slice(), &aac].concat()).unwrap();
        assert_eq!(sound(&dir.join("c.webm"), 10.).map(|s| (s.kind, s.kbps, s.full)), Some(("Opus", 128, false)));
        assert_eq!(sound(&dir.join("none.mp3"), 0.), None);
        let _ = std::fs::remove_dir_all(&dir);
        for f in std::env::var("NETHERFLOW_TAG_FILES").ok().and_then(|d| std::fs::read_dir(d).ok()).into_iter().flatten().flatten().map(|f| f.path()) {
            let s = sound(&f, 0.).unwrap();
            assert_eq!(f.file_stem().unwrap().to_string_lossy(), format!("{} {} {} {}", s.kind, s.bits, s.rate, s.kbps), "{}", f.display());
        }
    }

    /// A folder's songs read a few at once: every one, in the folder's order (a file that says nothing: its name's words).
    #[test]
    fn a_folder_keeps_its_order() {
        for n in [0, 1, 7, 45] {
            let l = super::tracks(&(0..n).map(|i| format!("no such folder/Artist {i} - Song {i}.mp3").into()).collect::<Vec<_>>());
            assert_eq!(l.iter().map(|t| format!("{}/{}", t.artist, t.title)).collect::<Vec<_>>(), (0..n).map(|i| format!("Artist {i}/Song {i}")).collect::<Vec<_>>());
        }
    }
}
