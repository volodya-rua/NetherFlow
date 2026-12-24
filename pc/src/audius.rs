// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// Audius as a catalogue of its own (Search's Audius songs): artists' own uploads, free to stream in full, found by the
// words typed — asked of Audius's public API with the app's name, as its terms ask — and played like any song (liked,
// in playlists, in the queue). Each is "au:<its id>", its cover Audius's own, "Audius" for its album and "from Audius" in
// the player; its stream is the one ahead.rs plays an artist's own upload by (stream.rs fetches the file once: each ask
// is a play counted there). Streaming only: never saved here (the song's no_save). What's sent: the words typed, with
// the app's name, and this computer's address, as any ask of a web service is; nothing else.
use crate::model::Track;
use crate::uploads::Ready;
use crate::{net, stream, App};
use serde_json::Value;

const API: &str = "https://api.audius.co/v1";

// the tracks of an answer: those it streams to anyone — not one behind a gate, taken down or not meant to be heard
fn tracks(j: &Value) -> Vec<Track> {
    let open = |t: &&Value| t["is_streamable"] != false && t["is_stream_gated"] != true && t["is_delete"] != true && t["is_unlisted"] != true;
    j["data"].as_array().into_iter().flatten().filter(open).filter_map(|t| {
        let s = |v: &Value| v.as_str().unwrap_or("").trim().to_string();
        let (id, title) = (s(&t["id"]), s(&t["title"]));
        if id.is_empty() || title.is_empty() {
            return None;
        }
        let art = ["480x480", "1000x1000", "150x150"].iter().map(|k| s(&t["artwork"][*k])).find(|a| a.starts_with("https://")).unwrap_or_default();
        let (artist, genre) = (s(&t["user"]["name"]), s(&t["genre"]));
        Some(Track { id: format!("au:{id}"), title, artist: if artist.is_empty() { "Audius".into() } else { artist }, album: "Audius".into(), dur: t["duration"].as_f64().unwrap_or(0.), art, genre, no_save: true, ..Default::default() })
    }).collect()
}

/// Audius's songs for words typed (none typed: what's trending there).
pub fn search(q: &str) -> Result<Vec<Track>, String> {
    let url = if q.trim().is_empty() { format!("{API}/tracks/trending?{}", net::query(&[("app_name", "NetherFlow"), ("limit", "20")])) } else { format!("{API}/tracks/search?{}", net::query(&[("query", q.trim()), ("app_name", "NetherFlow"), ("limit", "20")])) };
    let j: Value = serde_json::from_str(&net::get(&url, &[("User-Agent", net::UA)])?).map_err(|_| "Audius didn't answer".to_string())?;
    Ok(tracks(&j))
}

/// What plays an Audius song: its file through the app's door (None: not an Audius song).
pub fn ready(door: u16, t: &Track) -> Option<Ready> {
    let id = t.id.strip_prefix("au:").filter(|i| !i.is_empty())?;
    let url = format!("{API}/tracks/{}/stream?app_name=NetherFlow", net::enc(id));
    Some(Ready { url: stream::address(door, &url, "audio/mpeg"), vid: String::new(), itag: 0, mime: "audio/mpeg".into(), bitrate: 0, dur: t.dur, loud: 0., preview: None })
}

impl App {
    /// The status line of a song found: "live radio" for a station (stations.rs); an Audius song's is ahead.rs's.
    pub(crate) fn catalog_status(&self) -> String {
        match self.pl.current.as_ref().map(|c| c.id.as_str()) {
            Some(id) if id.starts_with("rd:") => format!("◆ live radio | from {}", crate::stations::CREDIT),
            _ => "◆ full song".into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // an open track is read; one behind a gate, with no id or taken down is left out; the cover is the 480 px one, https only
    #[test]
    fn open_tracks_only() {
        let j: Value = serde_json::json!({ "data": [
            { "id": "AbC", "title": "Moon", "duration": 201, "genre": "Lo-Fi", "user": { "name": "Fen" }, "artwork": { "480x480": "https://x.example/480.jpg", "150x150": "https://x.example/150.jpg" } },
            { "id": "Gate", "title": "Gated", "is_stream_gated": true, "user": { "name": "Fen" } },
            { "id": "Gone", "title": "Gone", "is_delete": true, "user": { "name": "Fen" } },
            { "id": "", "title": "No id", "user": { "name": "Fen" } },
            { "id": "Plain", "title": "Plain", "user": { "name": "" }, "artwork": { "480x480": "http://x.example/a.jpg" } },
        ] });
        let l = tracks(&j);
        assert_eq!(l.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), ["au:AbC", "au:Plain"]);
        assert_eq!((l[0].art.as_str(), l[0].dur, l[0].artist.as_str(), l[0].no_save), ("https://x.example/480.jpg", 201., "Fen", true));
        assert_eq!((l[1].art.as_str(), l[1].artist.as_str()), ("", "Audius"));
        assert!(ready(1, &l[0]).unwrap().url.contains("tracks%2FAbC%2Fstream"));
        assert!(ready(1, &Track { id: "ep:1".into(), ..Default::default() }).is_none());
    }
}
