use std::{
    ptr::NonNull,
    sync::{OnceLock, mpsc},
    time::Duration,
};

use block2::{DynBlock, RcBlock};
use days_core::Reminder;
use objc2::{
    AnyThread, define_class, msg_send,
    rc::Retained,
    runtime::{Bool, NSObject, NSObjectProtocol, ProtocolObject},
};
use objc2_foundation::{NSArray, NSBundle, NSDateComponents, NSError, NSString};
use objc2_user_notifications::*;
use tauri::AppHandle;

use super::Access;
use crate::{log::note, panel};

static APP: OnceLock<AppHandle> = OnceLock::new();
const PATIENCE: Duration = Duration::from_secs(3);

/// Asking for the notification center outside an app bundle ends the process.
fn center() -> Option<Retained<UNUserNotificationCenter>> {
    NSBundle::mainBundle().bundleIdentifier()?;
    Some(UNUserNotificationCenter::currentNotificationCenter())
}

define_class!(
    // SAFETY: NSObject has no subclassing requirements and Delegate does not implement Drop.
    #[unsafe(super(NSObject))]
    #[name = "DaysLeftNotificationDelegate"]
    struct Delegate;

    unsafe impl NSObjectProtocol for Delegate {}

    unsafe impl UNUserNotificationCenterDelegate for Delegate {
        // Without this macOS hides a reminder that arrives while the panel is in front.
        #[unsafe(method(userNotificationCenter:willPresentNotification:withCompletionHandler:))]
        fn will_present(
            &self,
            _center: &UNUserNotificationCenter,
            _notification: &UNNotification,
            done: &DynBlock<dyn Fn(UNNotificationPresentationOptions)>,
        ) {
            done.call((UNNotificationPresentationOptions::Banner
                | UNNotificationPresentationOptions::List
                | UNNotificationPresentationOptions::Sound,));
        }

        #[unsafe(method(userNotificationCenter:didReceiveNotificationResponse:withCompletionHandler:))]
        fn did_receive(
            &self,
            _center: &UNUserNotificationCenter,
            response: &UNNotificationResponse,
            done: &DynBlock<dyn Fn()>,
        ) {
            let event = response.notification().request().content().threadIdentifier().to_string();
            if let Some(app) = APP.get() {
                panel::open(app, Some(event).filter(|e| !e.is_empty()));
            }
            done.call(());
        }
    }
);

pub fn start(app: &AppHandle) {
    let _ = APP.set(app.clone());
    let Some(center) = center() else { return };
    let delegate: Retained<Delegate> = unsafe { msg_send![Delegate::alloc(), init] };
    center.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
    // The center does not keep its delegate, and this one has to last as long as the app.
    std::mem::forget(delegate);
}

pub fn access() -> Access {
    let Some(center) = center() else { return Access::Missing };
    let (tx, rx) = mpsc::channel();
    center.getNotificationSettingsWithCompletionHandler(&RcBlock::new(move |settings: NonNull<UNNotificationSettings>| {
        // SAFETY: the system passes a valid object for the length of the call.
        let _ = tx.send(unsafe { settings.as_ref() }.authorizationStatus());
    }));
    match rx.recv_timeout(PATIENCE) {
        Ok(UNAuthorizationStatus::Denied) => Access::Denied,
        Ok(UNAuthorizationStatus::NotDetermined) => Access::Unasked,
        Ok(_) => Access::Allowed,
        Err(_) => Access::Missing,
    }
}

pub fn ask() -> bool {
    let Some(center) = center() else { return false };
    let (tx, rx) = mpsc::channel();
    center.requestAuthorizationWithOptions_completionHandler(
        UNAuthorizationOptions::Alert | UNAuthorizationOptions::Sound,
        &RcBlock::new(move |granted: Bool, error: *mut NSError| {
            // SAFETY: null or a valid error for the length of the call.
            if let Some(error) = unsafe { error.as_ref() } {
                note(format!("notifications: {}", error.localizedDescription()));
            }
            let _ = tx.send(granted.as_bool());
        }),
    );
    // The answer comes when the user presses a button.
    rx.recv().unwrap_or(false)
}

pub fn waiting() -> Result<Vec<String>, String> {
    let Some(center) = center() else { return Ok(Vec::new()) };
    let (tx, rx) = mpsc::channel();
    center.getPendingNotificationRequestsWithCompletionHandler(&RcBlock::new(
        move |list: NonNull<NSArray<UNNotificationRequest>>| {
            // SAFETY: the system passes a valid array for the length of the call.
            let _ = tx.send(unsafe { list.as_ref() }.iter().map(|r| r.identifier().to_string()).collect());
        },
    ));
    rx.recv_timeout(PATIENCE).map_err(|_| "macOS did not answer".into())
}

pub fn delivered() -> Result<Vec<String>, String> {
    let Some(center) = center() else { return Ok(Vec::new()) };
    let (tx, rx) = mpsc::channel();
    center.getDeliveredNotificationsWithCompletionHandler(&RcBlock::new(move |list: NonNull<NSArray<UNNotification>>| {
        // SAFETY: as above.
        let _ = tx.send(unsafe { list.as_ref() }.iter().map(|n| n.request().identifier().to_string()).collect());
    }));
    rx.recv_timeout(PATIENCE).map_err(|_| "macOS did not answer".into())
}

pub fn was_shown(shown: &[String], id: &str) -> bool {
    shown.iter().any(|s| s == id)
}

pub fn set(list: &[Reminder]) -> Result<(), String> {
    let Some(center) = center() else { return Ok(()) };
    let stale: Vec<_> = waiting()?
        .into_iter()
        .filter(|id| !list.iter().any(|r| r.id == *id))
        .map(|id| NSString::from_str(&id))
        .collect();
    center.removePendingNotificationRequestsWithIdentifiers(&NSArray::from_retained_slice(&stale));
    for reminder in list {
        let when = NSDateComponents::new();
        when.setYear(reminder.at.year() as isize);
        when.setMonth(reminder.at.month() as isize);
        when.setDay(reminder.at.day() as isize);
        when.setHour(reminder.at.hour() as isize);
        when.setMinute(reminder.at.minute() as isize);
        let trigger = UNCalendarNotificationTrigger::triggerWithDateMatchingComponents_repeats(&when, false);
        // A request with an id that is already waiting takes its place.
        add(&center, &reminder.id, &reminder.title, &reminder.body, &reminder.event, Some(&trigger))?;
    }
    // Over its limit macOS drops requests and still reports success, so the list is read back.
    std::thread::sleep(Duration::from_millis(300));
    let now = waiting()?;
    let lost: Vec<_> = list.iter().map(|r| r.id.as_str()).filter(|id| !now.iter().any(|n| n == id)).collect();
    if lost.is_empty() { Ok(()) } else { Err(format!("macOS did not keep {}", lost.join(", "))) }
}

pub fn show(id: &str, title: &str, body: &str, event: &str) -> Result<(), String> {
    let Some(center) = center() else { return Err("not running from an app bundle".into()) };
    add(&center, id, title, body, event, None)
}

fn add(
    center: &UNUserNotificationCenter,
    id: &str,
    title: &str,
    body: &str,
    event: &str,
    trigger: Option<&UNNotificationTrigger>,
) -> Result<(), String> {
    let content = UNMutableNotificationContent::new();
    content.setTitle(&NSString::from_str(title));
    content.setBody(&NSString::from_str(body));
    content.setThreadIdentifier(&NSString::from_str(event));
    content.setSound(Some(&UNNotificationSound::defaultSound()));
    let request = UNNotificationRequest::requestWithIdentifier_content_trigger(&NSString::from_str(id), &content, trigger);
    let (tx, rx) = mpsc::channel();
    let done = RcBlock::new(move |error: *mut NSError| {
        // SAFETY: null or a valid error for the length of the call.
        let _ = tx.send(unsafe { error.as_ref() }.map(|e| e.localizedDescription().to_string()));
    });
    center.addNotificationRequest_withCompletionHandler(&request, Some(&done));
    match rx.recv_timeout(PATIENCE) {
        Ok(Some(error)) => Err(error),
        _ => Ok(()),
    }
}
