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
use crate::log::note;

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
            note(format!("{key}: {e}"));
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
        Err(e) => {
            note(format!("notification setting: {e}"));
            Access::Allowed
        }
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

/// One reminder that Windows refuses does not keep the others from being set.
pub fn set(list: &[Reminder]) -> std::result::Result<(), String> {
    let notifier = notifier().map_err(|e| format!("no notifier, {e}"))?;
    let mut trouble = Vec::new();
    if notifier.Setting().is_err()
        && let Err(e) = introduce(&notifier)
    {
        trouble.push(format!("introducing the app, {e}"));
    }
    match notifier.GetScheduledToastNotifications() {
        Ok(waiting) => {
            for old in waiting {
                if let Err(e) = notifier.RemoveFromSchedule(&old) {
                    trouble.push(format!("taking one away, {e}"));
                }
            }
        }
        Err(e) => trouble.push(format!("reading the list, {e}")),
    }
    for reminder in list {
        if let Err(e) = schedule(&notifier, reminder) {
            trouble.push(format!("{} at {}, {e}", reminder.id, reminder.at));
        }
    }
    let held = waiting().map(|w| w.len());
    if held != Ok(list.len()) {
        trouble.push(format!("Windows holds {held:?} of {}", list.len()));
    }
    if trouble.is_empty() { Ok(()) } else { Err(trouble.join("; ")) }
}

/// Windows takes reminders from an app that has never shown a notification, and then drops each of
/// them when its time comes. Until the first one it has no setting for the app either. That first
/// one may stay out of sight and be taken away at once.
fn introduce(notifier: &ToastNotifier) -> Result<()> {
    let (tag, group) = (tag("first"), HSTRING::from(GROUP));
    let first = ToastNotification::CreateToastNotification(&toast("DaysLeft", "", "")?)?;
    first.SetTag(&tag)?;
    first.SetGroup(&group)?;
    first.SetSuppressPopup(true)?;
    notifier.Show(&first)?;
    ToastNotificationManager::History()?.RemoveGroupedTagWithId(&tag, &group, ID.get().expect("start() runs first"))
}

fn schedule(notifier: &ToastNotifier, reminder: &Reminder) -> Result<()> {
    let Ok(at) = TimeZone::system().to_timestamp(reminder.at) else { return Ok(()) };
    // Windows counts in units of 100 ns from the year 1601.
    let ticks = (at.as_second() + 11_644_473_600) * 10_000_000;
    let toast = ScheduledToastNotification::CreateScheduledToastNotification(
        &toast(&reminder.title, &reminder.body, &reminder.event)?,
        DateTime { UniversalTime: ticks },
    )?;
    toast.SetTag(&tag(&reminder.id))?;
    toast.SetGroup(&HSTRING::from(GROUP))?;
    notifier.AddToSchedule(&toast)
}

pub fn waiting() -> std::result::Result<Vec<String>, String> {
    let tags = || -> Result<Vec<String>> {
        notifier()?.GetScheduledToastNotifications()?.into_iter().map(|t| Ok(t.Tag()?.to_string())).collect()
    };
    tags().map_err(|e| e.to_string())
}

/// Tags, which was_shown below knows how to compare.
pub fn delivered() -> std::result::Result<Vec<String>, String> {
    let tags = || -> Result<Vec<String>> {
        let id = ID.get().expect("start() runs first");
        ToastNotificationManager::History()?
            .GetHistoryWithId(id)?
            .into_iter()
            .map(|t| Ok(t.Tag()?.to_string()))
            .collect()
    };
    tags().map_err(|e| e.to_string())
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

#[cfg(test)]
mod tests {
    use jiff::{Span, ZonedDateTime};

    use super::*;

    /// Talks to the real notification service, without a window and without the rest of the app.
    #[test]
    fn windows_keeps_reminders() {
        let id = "io.github.phamkhanhminhman97.daysleft.test";
        set_value(&format!(r"Software\Classes\AppUserModelId\{id}"), "DisplayName", "DaysLeft test").unwrap();
        name(id);
        let now = ZonedDateTime::now().datetime();
        let ahead = |days: i32| Reminder {
            id: format!("try-{days}"),
            event: "try".into(),
            at: now.checked_add(Span::new().days(days)).unwrap(),
            title: "Thử <lời nhắc> & \"dấu\"".into(),
            body: "Thứ Bảy 6/2/2027".into(),
        };
        let all: Vec<_> = [1, 40, 200, 390].map(ahead).into();
        assert_eq!(set(&all), Ok(()));
        // Without a setting for the app, Windows would drop them when they come due.
        assert!(notifier().and_then(|n| n.Setting()).is_ok());
        assert_eq!(delivered(), Ok(vec![]));
        // Setting them again leaves no doubles, and an empty list leaves nothing.
        assert_eq!(set(&all[..2]), Ok(()));
        assert_eq!(waiting().map(|w| w.len()), Ok(2));
        assert_eq!(set(&[]), Ok(()));
    }
}
