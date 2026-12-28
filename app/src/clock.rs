//! Notices a new day, a machine that wakes up and a clock that is changed, and makes up for
//! reminders that were due while the machine was off.

use std::{thread, time::Duration};

use days_core::Reminder;
use jiff::{Span, ZonedDateTime, civil::DateTime};
use tauri::{AppHandle, Manager};

use crate::{App, event_in, log::note, notify, panel, refresh, today};

/// macOS tells the app about a new day and about waking up. On Windows a short look at the clock
/// each minute stands in for that.
const TICK: Duration = if cfg!(windows) { Duration::from_secs(60) } else { Duration::from_secs(30 * 60) };

pub fn mark_alive(app: &AppHandle) {
    let state = app.state::<App>();
    let mut store = state.store.lock().unwrap();
    store.state.last_alive = Some(ZonedDateTime::now().datetime());
    store.save_state();
}

pub fn start(app: &AppHandle) {
    #[cfg(target_os = "macos")]
    observe(app);
    let app = app.clone();
    thread::spawn(move || {
        first_run(&app);
        let last = app.state::<App>().store.lock().unwrap().state.last_alive;
        refresh(&app);
        if let Some(last) = last {
            // Leave the system time to show what it kept for us before looking for gaps.
            thread::sleep(Duration::from_secs(15));
            make_up(&app, last);
        }
        mark_alive(&app);
        let mut seen = ZonedDateTime::now();
        let mut saved = seen.clone();
        let mut day = today();
        loop {
            thread::sleep(until_next(&seen));
            let now = ZonedDateTime::now();
            let slept = now.timestamp().as_second() - seen.timestamp().as_second() > TICK.as_secs() as i64 + 240;
            if today() != day || slept || now.offset() != seen.offset() || now.timestamp() < seen.timestamp() {
                day = today();
                refresh(&app);
            }
            // Windows drops a reminder that came due more than five minutes before it woke.
            if cfg!(windows) && slept {
                thread::sleep(Duration::from_secs(15));
                make_up(&app, seen.datetime());
            }
            // A slide show changes the wallpaper without telling anyone.
            #[cfg(windows)]
            panel::look(&app);
            if now.timestamp().as_second() - saved.timestamp().as_second() >= 30 * 60 {
                mark_alive(&app);
                saved = now.clone();
            }
            seen = now;
        }
    });
}

/// The next tick, or just past midnight if that is sooner.
fn until_next(now: &ZonedDateTime) -> Duration {
    let midnight = now.tomorrow().and_then(|t| t.start_of_day()).map(|t| t.timestamp().as_second());
    let left = midnight.map_or(TICK, |m| Duration::from_secs((m - now.timestamp().as_second()).max(0) as u64 + 1));
    left.min(TICK)
}

/// The app has no window and no icon in the Dock, so the first start shows where it lives. On Windows
/// each start puts the widget on the desktop.
fn first_run(app: &AppHandle) {
    let first = {
        let state = app.state::<App>();
        let mut store = state.store.lock().unwrap();
        let first = !store.state.welcomed;
        store.state.welcomed = true;
        store.save_state();
        first
    };
    let clicked = event_in(&std::env::args().collect::<Vec<_>>());
    if cfg!(windows) || first {
        // The menu bar needs a moment to give the icon its place.
        thread::sleep(Duration::from_millis(600));
        panel::open(app, clicked);
    }
    let app = app.clone();
    // Asked at every start: macOS puts the question to the user once and answers by itself after
    // that. Its status cannot tell the two apart, as it says Denied before the first question too.
    // The question stays on screen until it is answered.
    thread::spawn(move || {
        let allowed = notify::ask();
        note(format!("notifications allowed: {allowed}"));
        refresh(&app);
    });
}

fn make_up(app: &AppHandle, since: DateTime) {
    let state = app.state::<App>();
    let now = ZonedDateTime::now().datetime();
    // A reminder due in the last minutes may still be on its way.
    let until = now.saturating_sub(Span::new().minutes(5));
    if until <= since {
        return;
    }
    let missed = {
        let store = state.store.lock().unwrap();
        days_core::between(&store.events, store.state.time(), since, until)
    };
    let shown = notify::delivered().unwrap_or_else(|e| {
        note(format!("shown reminders: {e}"));
        Vec::new()
    });
    let clicked = state.panel.clicked.lock().unwrap().clone();
    let missed: Vec<Reminder> =
        missed.into_iter().filter(|r| !notify::was_shown(&shown, &r.id) && !clicked.contains(&r.event)).collect();
    let Some((id, title, body, event)) = summary(&missed, app) else { return };
    if let Err(e) = notify::show(&id, &title, &body, &event) {
        note(format!("missed reminders: {e}"));
    }
}

/// One notification for everything missed, worded for today and leaving out what is over.
fn summary(missed: &[Reminder], app: &AppHandle) -> Option<(String, String, String, String)> {
    let state = app.state::<App>();
    let store = state.store.lock().unwrap();
    let mut lines: Vec<(jiff::civil::Date, String, String)> = store
        .events
        .iter()
        .filter(|e| missed.iter().any(|r| r.event == e.id))
        .filter_map(|e| {
            let day = days_core::next(e, today())?;
            let left = days_core::say(today(), day);
            Some((day, e.id.clone(), if day == today() { format!("Hôm nay là {}", e.name) } else { format!("{} còn {left}", e.name) }))
        })
        .collect();
    lines.sort();
    let (day, event, first) = lines.first()?.clone();
    let body = if lines.len() == 1 {
        days_core::date_text(day)
    } else {
        lines[1..].iter().map(|l| l.2.as_str()).collect::<Vec<_>>().join("\n")
    };
    Some((format!("missed-{}", today()), first, body, event))
}

#[cfg(target_os = "macos")]
fn observe(app: &AppHandle) {
    use std::ptr::NonNull;

    use block2::RcBlock;
    use objc2_app_kit::{NSWorkspace, NSWorkspaceDidWakeNotification};
    use objc2_foundation::{
        NSCalendarDayChangedNotification, NSNotification, NSNotificationCenter, NSSystemClockDidChangeNotification,
        NSSystemTimeZoneDidChangeNotification,
    };

    let listen = |center: &NSNotificationCenter, name| {
        let app = app.clone();
        let block = RcBlock::new(move |_: NonNull<NSNotification>| refresh(&app));
        // SAFETY: the block may run on any thread, and refresh is made for that.
        let token = unsafe { center.addObserverForName_object_queue_usingBlock(Some(name), None, None, &block) };
        // It listens for as long as the app runs.
        std::mem::forget(token);
    };
    let center = NSNotificationCenter::defaultCenter();
    // SAFETY: constants of the system frameworks.
    unsafe {
        listen(&center, NSCalendarDayChangedNotification);
        listen(&center, NSSystemClockDidChangeNotification);
        listen(&center, NSSystemTimeZoneDidChangeNotification);
        listen(&NSWorkspace::sharedWorkspace().notificationCenter(), NSWorkspaceDidWakeNotification);
    }
}
