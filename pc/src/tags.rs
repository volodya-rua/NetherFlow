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

pub fn read(path: &Path) -> Tags {
    let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let (a, t) = stem.split_once(" - ").map_or(("", stem.as_str()), |(a, b)| (a.trim(), b.trim()));
    let mut out = Tags { title: t.into(), artist: a.into(), ..Default::default() };
    let Ok(f) = std::fs::File::open(path) else { return out };
    let mut hint = Hint::new();
    if let Some(e) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(e);
    }
    let mss = MediaSourceStream::new(Box::new(f), Default::default());
    let Ok(mut p) = symphonia::default::get_probe().format(&hint, mss, &FormatOptions::default(), &MetadataOptions::default()) else { return out };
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
    /// A folder's songs read a few at once: every one, in the folder's order (a file that says nothing: its name's words).
    #[test]
    fn a_folder_keeps_its_order() {
        for n in [0, 1, 7, 45] {
            let l = super::tracks(&(0..n).map(|i| format!("no such folder/Artist {i} - Song {i}.mp3").into()).collect::<Vec<_>>());
            assert_eq!(l.iter().map(|t| format!("{}/{}", t.artist, t.title)).collect::<Vec<_>>(), (0..n).map(|i| format!("Artist {i}/Song {i}")).collect::<Vec<_>>());
        }
    }
}
