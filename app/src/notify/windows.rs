use std::{env, sync::OnceLock};

use days_core::Reminder;
use jiff::tz::TimeZone;
use tauri::{AppHandle, Manager};
use windows::{
    Data::Xml::Dom::XmlDocument,
    Foundation::DateTime,
    UI::Notifications::{
        NotificationSetting, ScheduledToastNotification, ToastNotification, ToastNotificationManager, ToastNotifier,
    },
    Win32::System::Registry::{HKEY_CURRENT_USER, REG_SZ, RegSetKeyValueW},
    core::{HSTRING, PCWSTR, Result},
};

use super::Access;

static ID: OnceLock<HSTRING> = OnceLock::new();
const GROUP: &str = "daysleft";

/// Windows shows notifications only for an app it knows by name. An app without a package gives
/// its name in the registry, under the user's own keys.
pub fn start(app: &AppHandle) {
    let id = app.config().identifier.clone();
    let exe = env::current_exe().unwrap_or_default().display().to_string();
    let icon = app.path().app_data_dir().unwrap_or_default().join("icon.png");
    let _ = std::fs::write(&icon, include_bytes!("../../icons/128x128.png"));
    for (key, name, value) in [
        (format!(r"Software\Classes\AppUserModelId\{id}"), "DisplayName", "DaysLeft".to_string()),
        (format!(r"Software\Classes\AppUserModelId\{id}"), "IconUri", icon.display().to_string()),
        // A click on a notification opens daysleft://event/…, which starts the app if it is closed.
        (r"Software\Classes\daysleft".into(), "", "URL:DaysLeft".into()),
        (r"Software\Classes\daysleft".into(), "URL Protocol", String::new()),
        (r"Software\Classes\daysleft\shell\open\command".into(), "", format!("\"{exe}\" \"%1\"")),
    ] {
        if let Err(e) = set_value(&key, name, &value) {
            eprintln!("{key}: {e}");
        }
    }
    name(&id);
}

pub fn name(id: &str) {
    let _ = ID.set(HSTRING::from(id));
}

fn set_value(key: &str, name: &str, value: &str) -> Result<()> {
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (key, name, value) = (wide(key), wide(name), wide(value));
    // SAFETY: all three end in a zero and outlive the call, and the length is the value's own.
    unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            PCWSTR(key.as_ptr()),
            PCWSTR(name.as_ptr()),
            REG_SZ.0,
            Some(value.as_ptr().cast()),
            (value.len() * 2) as u32,
        )
        .ok()
    }
}

fn notifier() -> Result<ToastNotifier> {
    ToastNotificationManager::CreateToastNotifierWithId(ID.get().expect("start() runs first"))
}

pub fn access() -> Access {
    match notifier().and_then(|n| n.Setting()) {
        Ok(NotificationSetting::Enabled) => Access::Allowed,
        Ok(_) => Access::Denied,
        // Windows has no setting for an app until its first notification.
        Err(_) => Access::Allowed,
    }
}

pub fn ask() -> bool {
    true
}

fn text(value: &str) -> String {
    value.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn toast(title: &str, body: &str, event: &str) -> Result<XmlDocument> {
    let xml = XmlDocument::new()?;
    xml.LoadXml(&HSTRING::from(format!(
        r#"<toast activationType="protocol" launch="daysleft://event/{}"><visual><binding template="ToastGeneric"><text>{}</text><text>{}</text></binding></visual></toast>"#,
        text(event),
        text(title),
        text(body)
    )))?;
    Ok(xml)
}

/// Windows allows 64 characters in a tag, and ids can be longer.
fn tag(id: &str) -> HSTRING {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut hasher = DefaultHasher::new();
    id.hash(&mut hasher);
    HSTRING::from(format!("{:016x}", hasher.finish()))
}

pub fn set(list: &[Reminder]) -> std::result::Result<(), String> {
    replace(list).map_err(|e| e.to_string())
}

fn replace(list: &[Reminder]) -> Result<()> {
    let notifier = notifier()?;
    for old in notifier.GetScheduledToastNotifications()? {
        notifier.RemoveFromSchedule(&old)?;
    }
    for reminder in list {
        let Ok(at) = TimeZone::system().to_timestamp(reminder.at) else { continue };
        // Windows counts in units of 100 ns from the year 1601.
        let ticks = (at.as_second() + 11_644_473_600) * 10_000_000;
        let toast = ScheduledToastNotification::CreateScheduledToastNotification(
            &toast(&reminder.title, &reminder.body, &reminder.event)?,
            DateTime { UniversalTime: ticks },
        )?;
        toast.SetTag(&tag(&reminder.id))?;
        toast.SetGroup(&HSTRING::from(GROUP))?;
        notifier.AddToSchedule(&toast)?;
    }
    Ok(())
}

pub fn waiting() -> Vec<String> {
    let tags = || -> Result<Vec<String>> {
        notifier()?.GetScheduledToastNotifications()?.into_iter().map(|t| Ok(t.Tag()?.to_string())).collect()
    };
    tags().unwrap_or_default()
}

/// Tags, which was_shown below knows how to compare.
pub fn delivered() -> Vec<String> {
    let tags = || -> Result<Vec<String>> {
        let id = ID.get().expect("start() runs first");
        ToastNotificationManager::History()?
            .GetHistoryWithId(id)?
            .into_iter()
            .map(|t| Ok(t.Tag()?.to_string()))
            .collect()
    };
    tags().unwrap_or_default()
}

pub fn was_shown(shown: &[String], id: &str) -> bool {
    let tag = tag(id).to_string();
    shown.contains(&tag)
}

pub fn show(id: &str, title: &str, body: &str, event: &str) -> std::result::Result<(), String> {
    let send = || -> Result<()> {
        let toast = ToastNotification::CreateToastNotification(&toast(title, body, event)?)?;
        toast.SetTag(&tag(id))?;
        toast.SetGroup(&HSTRING::from(GROUP))?;
        notifier()?.Show(&toast)
    };
    send().map_err(|e| e.to_string())
}
