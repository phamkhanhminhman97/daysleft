//! Reminders are handed to the system ahead of time, so they arrive with the app closed. The Tauri
//! notification plugin cannot do that on a desktop: it ignores the schedule and shows them at once.

use days_core::Reminder;
use tauri::AppHandle;

use crate::log::note;

#[cfg(target_os = "macos")]
#[path = "macos.rs"]
mod system;
#[cfg(windows)]
#[path = "windows.rs"]
mod system;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(windows, allow(dead_code))]
pub enum Access {
    Allowed,
    Denied,
    /// macOS has not asked the user yet.
    Unasked,
    /// Run outside an app bundle, where macOS has no notifications to give.
    Missing,
}

/// Prepares the system side. A click on a notification opens the panel on its event.
pub fn start(app: &AppHandle) {
    system::start(app);
}

/// Enough of start() to ask the system questions without the app running.
pub fn prepare() {
    #[cfg(windows)]
    system::name("io.github.phamkhanhminhman97.daysleft");
}

/// These wait for an answer from the system, so they are not for the main thread.
pub fn access() -> Access {
    system::access()
}

pub fn ask() -> bool {
    system::ask()
}

/// Makes the waiting reminders exactly these.
pub fn set(list: &[Reminder]) -> Result<(), String> {
    system::set(list)
}

/// The reminders the system has shown and still lists, to be asked about with was_shown.
pub fn delivered() -> Result<Vec<String>, String> {
    system::delivered()
}

pub fn was_shown(shown: &[String], id: &str) -> bool {
    system::was_shown(shown, id)
}

pub fn waiting() -> Result<Vec<String>, String> {
    system::waiting()
}

pub fn show(id: &str, title: &str, body: &str, event: &str) -> Result<(), String> {
    system::show(id, title, body, event)
}

pub fn open_settings() {
    let page = if cfg!(windows) {
        "ms-settings:notifications"
    } else {
        "x-apple.systempreferences:com.apple.Notifications-Settings.extension"
    };
    let opener = if cfg!(windows) { "explorer.exe" } else { "/usr/bin/open" };
    if let Err(e) = std::process::Command::new(opener).arg(page).spawn() {
        note(format!("{opener} {page}: {e}"));
    }
}
