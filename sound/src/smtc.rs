// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// Windows' media controls for the engine's music: the keyboard's media keys, a headset's buttons, the player in the
// volume pop-up and on the lock screen. Chrome showed its own player there and it went with Chrome's sound, so the
// engine shows the song itself (op "meta" from the page; playing or paused, and the time, from its players) and hands
// the buttons back to the page as "key" events, named as the page's media actions are (mediaSession's names). Through
// a MediaPlayer of Windows' own with its own commands off: no window needed. Shown from the first song on.
use std::sync::mpsc;
use windows::core::{Ref, HSTRING};
use windows::Foundation::{TimeSpan, TypedEventHandler, Uri};
use windows::Media::Playback::MediaPlayer;
use windows::Media::{
    MediaPlaybackStatus, MediaPlaybackType, PlaybackPositionChangeRequestedEventArgs, SystemMediaTransportControls, SystemMediaTransportControlsButton,
    SystemMediaTransportControlsButtonPressedEventArgs, SystemMediaTransportControlsTimelineProperties,
};
use windows::Storage::Streams::RandomAccessStreamReference;

pub enum Msg {
    Meta { title: String, artist: String, album: String, art: String },
    State { status: u8, t: f64, d: f64 }, // (status: 0 nothing, 1 paused, 2 playing)
}

pub fn start(tx: mpsc::Sender<String>) -> mpsc::Sender<Msg> {
    let (s, r) = mpsc::channel::<Msg>();
    std::thread::spawn(move || {
        // (the native app's tests — its one change to this copy of the engine: with NETHERFLOW_NO_MEDIA_BOX set, nothing is
        // shown in Windows' media box and no media key is taken from whatever the person is really listening to)
        if std::env::var_os("NETHERFLOW_NO_MEDIA_BOX").is_some() {
            for _ in r {}
            return;
        }
        unsafe {
            let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
        }
        let (mut c, mut meta): (Option<(MediaPlayer, SystemMediaTransportControls)>, Option<Msg>) = (None, None);
        for m in r {
            if c.is_none() {
                // (shown once a song is loaded, not before: the song's details kept till then)
                if matches!(m, Msg::Meta { .. }) {
                    meta = Some(m);
                    continue;
                }
                if matches!(m, Msg::State { status: 0, .. }) {
                    continue;
                }
                c = make(tx.clone()).ok(); // (none here: the music plays all the same, without them)
                if let (Some((_, s)), Some(mm)) = (&c, meta.take()) {
                    let _ = apply(s, mm);
                }
            }
            if let Some((_, s)) = &c {
                let _ = apply(s, m);
            }
        }
    });
    s
}

fn make(tx: mpsc::Sender<String>) -> windows::core::Result<(MediaPlayer, SystemMediaTransportControls)> {
    let p = MediaPlayer::new()?;
    p.CommandManager()?.SetIsEnabled(false)?;
    let c = p.SystemMediaTransportControls()?;
    c.SetIsEnabled(true)?;
    c.SetIsPlayEnabled(true)?;
    c.SetIsPauseEnabled(true)?;
    c.SetIsNextEnabled(true)?;
    c.SetIsPreviousEnabled(true)?;
    c.SetIsStopEnabled(true)?;
    let t = tx.clone();
    c.ButtonPressed(&TypedEventHandler::new(move |_: Ref<SystemMediaTransportControls>, a: Ref<SystemMediaTransportControlsButtonPressedEventArgs>| {
        let k = match a.ok()?.Button()? {
            SystemMediaTransportControlsButton::Play => "play",
            SystemMediaTransportControlsButton::Pause => "pause",
            SystemMediaTransportControlsButton::Next => "nexttrack",
            SystemMediaTransportControlsButton::Previous => "previoustrack",
            SystemMediaTransportControlsButton::Stop => "stop",
            SystemMediaTransportControlsButton::FastForward => "seekforward",
            SystemMediaTransportControlsButton::Rewind => "seekbackward",
            _ => return Ok(()),
        };
        let _ = t.send(format!("{{\"ev\":\"key\",\"k\":\"{k}\"}}"));
        Ok(())
    }))?;
    c.PlaybackPositionChangeRequested(&TypedEventHandler::new(move |_: Ref<SystemMediaTransportControls>, a: Ref<PlaybackPositionChangeRequestedEventArgs>| {
        let s = a.ok()?.RequestedPlaybackPosition()?.Duration as f64 / 1e7;
        let _ = tx.send(format!("{{\"ev\":\"key\",\"k\":\"seekto\",\"t\":{s:.3}}}"));
        Ok(())
    }))?;
    Ok((p, c))
}

fn apply(c: &SystemMediaTransportControls, m: Msg) -> windows::core::Result<()> {
    match m {
        Msg::Meta { title, artist, album, art } => {
            let u = c.DisplayUpdater()?;
            u.ClearAll()?;
            u.SetType(MediaPlaybackType::Music)?;
            let p = u.MusicProperties()?;
            p.SetTitle(&HSTRING::from(title))?;
            p.SetArtist(&HSTRING::from(artist))?;
            p.SetAlbumTitle(&HSTRING::from(album))?;
            if art.starts_with("https://") {
                u.SetThumbnail(&RandomAccessStreamReference::CreateFromUri(&Uri::CreateUri(&HSTRING::from(art))?)?)?;
            }
            u.Update()
        }
        Msg::State { status, t, d } => {
            c.SetPlaybackStatus(match status {
                2 => MediaPlaybackStatus::Playing,
                1 => MediaPlaybackStatus::Paused,
                _ => MediaPlaybackStatus::Stopped,
            })?;
            if d > 0. {
                let ts = |s: f64| TimeSpan { Duration: (s.clamp(0., d) * 1e7) as i64 };
                let l = SystemMediaTransportControlsTimelineProperties::new()?;
                l.SetStartTime(ts(0.))?;
                l.SetEndTime(ts(d))?;
                l.SetMinSeekTime(ts(0.))?;
                l.SetMaxSeekTime(ts(d))?;
                l.SetPosition(ts(t))?;
                c.UpdateTimelineProperties(&l)?;
            }
            Ok(())
        }
    }
}
