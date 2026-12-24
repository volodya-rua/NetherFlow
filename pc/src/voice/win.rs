// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// Voice control without the voice pack (the desktop helper's voice.rs, moved in): one sentence from the microphone, as
// words — Microsoft's online dictation where Windows' own "Online speech recognition" setting is on (as Windows' voice
// typing uses it), else Windows' offline recognizer, helped by the library's own names (its artists, playlists and songs:
// what's said is most likely one of them) and the app's commands, with plain dictation for anything else. Nothing's kept:
// the sound goes to the recognizer, the words come back. `wav`: a recording in place of the mic (the tests', never the
// app's: then never online).
use super::{Msg, Say};
use std::sync::atomic::{AtomicU64, Ordering::SeqCst};
use std::time::{Duration, Instant};
use windows::core::{w, IUnknown, Interface, HSTRING, PCWSTR, PWSTR};
use windows::Win32::Foundation::LPARAM;
use windows::Win32::Media::Speech::*;
use windows::Win32::System::Com::*;

static TURN: AtomicU64 = AtomicU64::new(0); // (the listening now: a newer one, or a stop, ends it)

const CMDS: &[&str] = &[
    "next", "next song", "skip", "previous", "previous song", "go back", "pause", "stop", "play", "resume", "carry on", "louder", "quieter",
    "volume up", "volume down", "turn it up", "turn it down", "shuffle", "shuffle off", "repeat this", "repeat off", "like this",
    "like this song", "what's playing", "what song is this", "songs like this", "play my liked songs", "play my downloads", "sing",
];

pub fn listen(id: u64, words: Vec<String>, wav: String, say: Say) {
    let me = TURN.fetch_add(1, SeqCst) + 1;
    std::thread::spawn(move || {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        // (online only where Windows' own setting allows it, and never for a test's recording)
        let (text, why) = (wav.is_empty() && online_allowed()).then(|| online(me, id, &say)).flatten().unwrap_or_else(|| {
            if TURN.load(SeqCst) != me {
                return nothing();
            }
            unsafe { offline(me, id, &words, &wav, &say) }.unwrap_or_else(|_| (String::new(), "no microphone".into()))
        });
        say(Msg::Done(id, text, why));
    });
}

pub fn stop() {
    TURN.fetch_add(1, SeqCst);
}

fn nothing() -> (String, String) {
    (String::new(), "nothing heard".into())
}

fn online_allowed() -> bool {
    use windows::Win32::System::Registry::*;
    let (mut v, mut n) = (0u32, 4u32);
    let r = unsafe { RegGetValueW(HKEY_CURRENT_USER, w!("Software\\Microsoft\\Speech_OneCore\\Settings\\OnlineSpeechPrivacy"), w!("HasAccepted"), RRF_RT_REG_DWORD, None, Some(&mut v as *mut u32 as *mut _), Some(&mut n)) };
    r.is_ok() && v == 1
}

// Microsoft's online dictation (Windows.Media.SpeechRecognition): its words, or None — not heard so, then offline
fn online(me: u64, id: u64, say: &Say) -> Option<(String, String)> {
    use windows::Foundation::TimeSpan;
    use windows::Media::SpeechRecognition::*;
    let go = || -> windows::core::Result<Option<(String, String)>> {
        let sr = SpeechRecognizer::new()?;
        if sr.CompileConstraintsAsync()?.join()?.Status()? != SpeechRecognitionResultStatus::Success {
            return Ok(None);
        }
        let t = sr.Timeouts()?;
        t.SetInitialSilenceTimeout(TimeSpan { Duration: 60_000_000 })?; // (6 s, in 100 ns)
        t.SetEndSilenceTimeout(TimeSpan { Duration: 12_000_000 })?;
        say(Msg::Listening(id));
        let op = sr.RecognizeAsync()?;
        while op.Status()?.0 == 0 {
            // (Started: still listening)
            if TURN.load(SeqCst) != me {
                let _ = op.Cancel();
                return Ok(Some(nothing()));
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        let r = op.join()?;
        Ok((r.Status()? == SpeechRecognitionResultStatus::Success).then(|| (r.Text().map(|t| t.to_string()).unwrap_or_default(), String::new())))
    };
    go().ok().flatten()
}

// Windows' offline recognizer (SAPI's, as System.Speech used it): the app's commands, the library's names (with or
// without "play" before them), plain dictation for anything else. A near miss of a command that it turns down is heard
// again as plain words — the same sound, kept for it (with them all at once it settles on the near miss: "what is the
// weather like today" was "what song is this", turned down, and nothing)
unsafe fn offline(me: u64, id: u64, words: &[String], wav: &str, say: &Say) -> windows::core::Result<(String, String)> {
    let Some(engine) = recognizer()? else { return Ok((String::new(), "language".into())) };
    let input: windows::core::Result<IUnknown> = if wav.is_empty() {
        CoCreateInstance(&SpMMAudioIn, None, CLSCTX_ALL) // (the default microphone)
    } else {
        CoCreateInstance::<_, ISpStream>(&SpStream, None, CLSCTX_ALL).and_then(|s| {
            s.BindToFile(&HSTRING::from(wav), SPFM_OPEN_READONLY, None, None, 0)?;
            s.cast()
        })
    };
    let Ok(input) = input else { return Ok((String::new(), "no microphone".into())) };
    Ok(match pass(me, id, &engine, &input, Some(words), say)? {
        Heard::Words(v) => v,
        Heard::Missed(sound) => match pass(me, id, &engine, &sound, None, say)? {
            Heard::Words(v) => v,
            _ => nothing(),
        },
        Heard::Nothing => nothing(),
    })
}

enum Heard {
    Words((String, String)),
    Missed(IUnknown), // (turned down: its sound, to be heard again as plain words)
    Nothing,
}

// one go of the recognizer on a sound: with the commands and names (words), or (None) as plain words alone
unsafe fn pass(me: u64, id: u64, engine: &ISpObjectToken, input: &IUnknown, words: Option<&[String]>, say: &Say) -> windows::core::Result<Heard> {
    let reco: ISpRecognizer = CoCreateInstance(&SpInprocRecognizer, None, CLSCTX_ALL)?;
    reco.SetRecognizer(engine)?;
    if reco.SetInput(input, true).is_err() {
        return Ok(Heard::Words((String::new(), "no microphone".into())));
    }
    let ctx = reco.CreateRecoContext()?;
    ctx.SetNotifyWin32Event()?;
    let on = |e: SPEVENTENUM| 1u64 << e.0;
    let want = (1u64 << 30) | (1u64 << 33) | on(SPEI_RECOGNITION) | on(SPEI_FALSE_RECOGNITION) | on(SPEI_END_SR_STREAM) | on(SPEI_SOUND_START); // (30, 33: SAPI's own check bits)
    ctx.SetInterest(want, want)?;
    let _ = ctx.SetMaxAlternates(10);
    let mut grammars = Vec::new(); // (kept till the go's over)
    if let Some(words) = words {
        ctx.SetAudioOptions(SPAO_RETAIN_AUDIO, std::ptr::null(), std::ptr::null())?;
        grammars.push(commands(&ctx, words)?);
    }
    let d = ctx.CreateGrammar(2)?;
    d.LoadDictation(PCWSTR::null(), SPLO_STATIC)?;
    d.SetDictationState(SPRS_ACTIVE)?;
    grammars.push(d);
    // (an English recognizer is never sure of "Sid Sriram" or "Arijit Singh": a near match of the commands and names is let
    // through rather than thrown away — what it hears is most likely one of them)
    let _ = reco.SetPropertyNum(w!("CFGConfidenceRejectionThreshold"), 5);
    let _ = reco.SetPropertyNum(w!("ResponseSpeed"), 1200); // (1.2 s of quiet: the sentence's end)
    let _ = reco.SetPropertyNum(w!("ComplexResponseSpeed"), 1200);
    reco.SetRecoState(SPRST_ACTIVE)?;
    if words.is_some() {
        say(Msg::Listening(id));
    }
    let (t0, mut talking) = (Instant::now(), false);
    loop {
        // (6 s for someone to start talking, 12 in all)
        if TURN.load(SeqCst) != me || t0.elapsed() > Duration::from_secs(if talking { 12 } else { 6 }) {
            return Ok(Heard::Nothing);
        }
        let _ = ctx.WaitForNotifyEvent(100);
        loop {
            let (mut e, mut n) = (SPEVENT::default(), 0u32);
            if ctx.GetEvents(1, &mut e, &mut n).is_err() || n == 0 {
                break;
            }
            let (what, kind) = (SPEVENTENUM(e._bitfield & 0xffff), (e._bitfield >> 16) & 0xffff);
            if (what == SPEI_RECOGNITION || what == SPEI_FALSE_RECOGNITION) && kind == SPET_LPARAM_IS_OBJECT.0 && e.lParam.0 != 0 {
                let r = ISpRecoResult::from_raw(e.lParam.0 as *mut _);
                if what == SPEI_RECOGNITION {
                    return Ok(Heard::Words(said(&r)));
                }
                return Ok(match (words.is_some(), r.GetAudio(0, 0)) {
                    (true, Ok(sound)) => Heard::Missed(sound.cast()?),
                    _ => Heard::Nothing,
                });
            }
            free(kind, e.lParam);
            match what {
                SPEI_SOUND_START => talking = true,
                SPEI_FALSE_RECOGNITION | SPEI_END_SR_STREAM => return Ok(Heard::Nothing),
                _ => {}
            }
        }
    }
}

// the app's commands, and the library's names (with or without "play" before them), a little less likely
unsafe fn commands(ctx: &ISpRecoContext, words: &[String]) -> windows::core::Result<ISpRecoGrammar> {
    let g = ctx.CreateGrammar(1)?;
    let top = (SPRAF_TopLevel.0 | SPRAF_Active.0) as u32;
    let end = SPSTATEHANDLE(std::ptr::null_mut());
    let word = |from: SPSTATEHANDLE, to: SPSTATEHANDLE, s: &str| g.AddWordTransition(from, to, &HSTRING::from(s), w!(" "), SPWT_LEXICAL, 1., std::ptr::null());
    let mut c0 = end;
    g.GetRule(w!("cmds"), 0, top, true, &mut c0)?;
    for c in CMDS {
        word(c0, end, c)?;
    }
    let mut names: Vec<&str> = Vec::new();
    for n in words.iter().map(|w| w.trim()) {
        if (2..=40).contains(&n.chars().count()) && n.chars().all(|c| c.is_ascii_alphanumeric() || " '&.-".contains(c)) && !names.contains(&n) {
            names.push(n);
            if names.len() == 1500 {
                break;
            }
        }
    }
    if !names.is_empty() {
        let (mut n0, mut n1) = (end, end);
        g.GetRule(w!("names"), 0, top, true, &mut n0)?;
        g.CreateNewState(n0, &mut n1)?;
        g.AddWordTransition(n0, n1, PCWSTR::null(), PCWSTR::null(), SPWT_LEXICAL, 1., std::ptr::null())?; // (nothing before the name)
        for p in ["play", "play the playlist", "play songs by"] {
            word(n0, n1, p)?;
        }
        for n in &names {
            let _ = word(n1, end, n); // (one the recognizer can't take: left out)
        }
    }
    g.Commit(0)?;
    g.SetRuleState(PCWSTR::null(), std::ptr::null_mut(), SPRS_ACTIVE)?;
    if let Ok(g2) = g.cast::<ISpRecoGrammar2>() {
        let _ = g2.SetRuleWeight(w!("names"), 0, 0.9);
    }
    Ok(g)
}

unsafe fn said(r: &ISpRecoResult) -> (String, String) {
    let mut s = PWSTR::null();
    if r.GetText(u32::MAX, u32::MAX, true, &mut s, None).is_err() || s.is_null() {
        return nothing();
    }
    let t = s.to_string().unwrap_or_default();
    CoTaskMemFree(Some(s.0 as _));
    if t.is_empty() { nothing() } else { (t, String::new()) }
}

// an event's own object or text, let go of
unsafe fn free(kind: i32, l: LPARAM) {
    if l.0 == 0 {
        return;
    }
    match kind {
        1 | 2 => drop(IUnknown::from_raw(l.0 as *mut _)), // (a token, an object)
        3 | 4 => CoTaskMemFree(Some(l.0 as _)),            // (a pointer, a string)
        _ => {}
    }
}

// the recognizer for Windows' own language (as System.Speech picks it), else the first there is
unsafe fn recognizer() -> windows::core::Result<Option<ISpObjectToken>> {
    let cat: ISpObjectTokenCategory = CoCreateInstance(&SpObjectTokenCategory, None, CLSCTX_ALL)?;
    cat.SetId(SPCAT_RECOGNIZERS, false)?;
    let all = cat.EnumTokens(PCWSTR::null(), PCWSTR::null())?;
    let lang = format!("{:x}", windows::Win32::Globalization::GetUserDefaultUILanguage());
    let mut first = None;
    loop {
        let (mut t, mut n) = (None, 0u32);
        if all.Next(1, &mut t, Some(&mut n)).is_err() || n == 0 {
            break;
        }
        let Some(t) = t else { break };
        let langs = t
            .OpenKey(w!("Attributes"))
            .and_then(|k| k.GetStringValue(w!("Language")))
            .map(|p| {
                let s = p.to_string().unwrap_or_default();
                CoTaskMemFree(Some(p.0 as _));
                s
            })
            .unwrap_or_default();
        if langs.split(';').any(|l| l.trim().eq_ignore_ascii_case(&lang)) {
            return Ok(Some(t));
        }
        first.get_or_insert(t);
    }
    Ok(first)
}
