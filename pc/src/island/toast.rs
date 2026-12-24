// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// The system's notifications (the desktop helper's toast.rs): Windows' own toast, under the app's own name — its ID, with
// the name Windows shows for it kept in the person's own part of the registry. Clicked: `clicked(tag)`, which brings the
// window up. Each kept till it's long gone from the screen, so its click is heard.
use std::sync::Mutex;
use windows::core::{w, HSTRING};
use windows::Data::Xml::Dom::XmlDocument;
use windows::Foundation::TypedEventHandler;
use windows::UI::Notifications::{ToastNotification, ToastNotificationManager};

/// The app's ID on Windows (the Electron app's is …netherflow, the Rust shell's …netherflow.shell).
const AUMID: &str = "io.github.volodya_rua.netherflow.native";

static SHOWN: Mutex<Vec<ToastNotification>> = Mutex::new(Vec::new());

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

// (the name over its notifications: "NetherFlow", once a run. ponytail: no IconUri — the native app has no icon file of
// its own yet; Windows shows its plain one till it has)
fn register() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| unsafe {
        use windows::Win32::System::Registry::{RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ};
        let name: Vec<u16> = "NetherFlow".encode_utf16().chain([0]).collect();
        let key = HSTRING::from(format!(r"Software\Classes\AppUserModelId\{AUMID}"));
        let _ = RegSetKeyValueW(HKEY_CURRENT_USER, &key, w!("DisplayName"), REG_SZ.0, Some(name.as_ptr() as *const _), (name.len() * 2) as u32);
    });
}

/// A notification: its title, its line, and what it's for (`tag`, given back to `clicked` when it's clicked).
pub fn show(title: &str, body: &str, tag: &str, clicked: impl Fn(String) + Send + 'static) -> windows::core::Result<()> {
    register();
    let xml = format!(r#"<toast><visual><binding template="ToastGeneric"><text>{}</text><text>{}</text></binding></visual></toast>"#, esc(title), esc(body));
    let doc = XmlDocument::new()?;
    doc.LoadXml(&HSTRING::from(xml.as_str()))?;
    let t = ToastNotification::CreateToastNotification(&doc)?;
    let tag = tag.to_string();
    t.Activated(&TypedEventHandler::new(move |_, _| {
        clicked(tag.clone());
        Ok(())
    }))?;
    ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(AUMID))?.Show(&t)?;
    let mut s = SHOWN.lock().unwrap();
    s.push(t);
    let n = s.len();
    if n > 8 {
        s.drain(..n - 8); // (the last few: older ones are long gone from the screen)
    }
    Ok(())
}

/// A notification asking something: its buttons each a netherflow:// link (links.rs), opened as Windows opens one — handed
/// to the window already open (desktop.rs). `acts`: each button's words and link; `tag`: what `take_back` takes it down by
/// (16 characters at most); gone by itself after `secs`.
pub fn ask(title: &str, body: &str, acts: &[(&str, String)], tag: &str, secs: f64) -> windows::core::Result<()> {
    use windows::core::Interface;
    use windows::Foundation::{DateTime, IReference, PropertyValue};
    register();
    let buttons: String = acts.iter().map(|(w, l)| format!(r#"<action content="{}" arguments="{}" activationType="protocol"/>"#, esc(w), esc(l))).collect();
    let xml = format!(r#"<toast><visual><binding template="ToastGeneric"><text>{}</text><text>{}</text></binding></visual><actions>{buttons}</actions></toast>"#, esc(title), esc(body));
    let doc = XmlDocument::new()?;
    doc.LoadXml(&HSTRING::from(xml.as_str()))?;
    let t = ToastNotification::CreateToastNotification(&doc)?;
    t.SetTag(&HSTRING::from(tag))?;
    t.SetGroup(&HSTRING::from(GROUP))?;
    // (Windows' time: 100 ns steps since 1601)
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs_f64();
    let at = DateTime { UniversalTime: ((now + secs) * 1e7) as i64 + 116_444_736_000_000_000 };
    t.SetExpirationTime(&PropertyValue::CreateDateTime(at)?.cast::<IReference<DateTime>>()?)?;
    ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(AUMID))?.Show(&t)?;
    Ok(())
}

const GROUP: &str = "knock";

/// An asking notification taken down (what it asked has ended).
pub fn take_back(tag: &str) {
    if let Ok(h) = ToastNotificationManager::History() {
        let _ = h.RemoveGroupedTagWithId(&HSTRING::from(tag), &HSTRING::from(GROUP), &HSTRING::from(AUMID));
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn words_kept_as_words() {
        assert_eq!(super::esc(r#"Tom & "Jerry" <3"#), "Tom &amp; &quot;Jerry&quot; &lt;3");
    }
}
