use std::path::PathBuf;
use std::sync::Mutex;

use windows::core::{IInspectable, Interface, HSTRING};
use windows::Data::Xml::Dom::XmlDocument;
use windows::Foundation::TypedEventHandler;
use windows::UI::Notifications::{ToastActivatedEventArgs, ToastDismissedEventArgs, ToastNotification, ToastNotificationManager};

const AUMID: &str = "SteamDrop.App";

static LIVE: Mutex<Vec<(u64, ToastNotification)>> = Mutex::new(Vec::new());

fn icon_path() -> Option<PathBuf> {
    let base = std::env::var_os("LOCALAPPDATA")?;
    let dir = PathBuf::from(base).join("SteamDrop");
    std::fs::create_dir_all(&dir).ok()?;
    let p = dir.join("icon.ico");
    std::fs::write(&p, include_bytes!("../icons/icon.ico")).ok()?;
    Some(p)
}

pub fn register() {
    let Ok(key) = windows_registry::CURRENT_USER.create(format!("Software\\Classes\\AppUserModelId\\{AUMID}")) else {
        return;
    };
    let _ = key.set_string("DisplayName", "SteamDrop");
    if let Some(icon) = icon_path() {
        let _ = key.set_string("IconUri", icon.display().to_string());
    }
}

pub struct Ask {
    pub title: String,
    pub line1: String,
    pub line2: String,
    pub accept: String,
    pub decline: String,
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&apos;")
}

fn forget(toast: &ToastNotification) {
    LIVE.lock().unwrap().retain(|(_, t)| t != toast);
}

pub fn hide_peer(peer: u64) {
    let gone: Vec<ToastNotification> = {
        let mut live = LIVE.lock().unwrap();
        let (gone, keep): (Vec<_>, Vec<_>) = live.drain(..).partition(|(p, _)| *p == peer);
        *live = keep;
        gone.into_iter().map(|(_, t)| t).collect()
    };
    if gone.is_empty() {
        return;
    }
    if let Ok(n) = ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(AUMID)) {
        for t in gone {
            let _ = n.Hide(&t);
        }
    }
}

pub fn show(peer: u64, ask: Ask, on: impl Fn(Option<String>) + Send + Sync + 'static) -> windows::core::Result<()> {
    let xml = format!(
        r#"<toast duration="long" launch="open"><visual><binding template="ToastGeneric"><text>{}</text><text>{}</text><text>{}</text></binding></visual><actions><action content="{}" arguments="accept"/><action content="{}" arguments="decline"/></actions></toast>"#,
        esc(&ask.title),
        esc(&ask.line1),
        esc(&ask.line2),
        esc(&ask.accept),
        esc(&ask.decline)
    );
    let doc = XmlDocument::new()?;
    doc.LoadXml(&HSTRING::from(xml))?;
    let toast = ToastNotification::CreateToastNotification(&doc)?;

    toast.Activated(&TypedEventHandler::<ToastNotification, IInspectable>::new(move |sender, args| {
        if let Some(t) = sender.as_ref() {
            forget(t);
        }
        let action = args
            .as_ref()
            .and_then(|a| a.cast::<ToastActivatedEventArgs>().ok())
            .and_then(|a| a.Arguments().ok())
            .map(|s| s.to_string())
            .filter(|s| !s.is_empty() && s != "open");
        on(action);
        Ok(())
    }))?;
    toast.Dismissed(&TypedEventHandler::<ToastNotification, ToastDismissedEventArgs>::new(|sender, _| {
        if let Some(t) = sender.as_ref() {
            forget(t);
        }
        Ok(())
    }))?;

    {
        let mut live = LIVE.lock().unwrap();
        live.push((peer, toast.clone()));
        let extra = live.len().saturating_sub(32);
        live.drain(..extra);
    }
    ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(AUMID))?.Show(&toast)
}
