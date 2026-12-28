#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod clock;
mod log;
mod notify;
#[cfg(target_os = "macos")]
mod panel;
#[cfg(windows)]
#[path = "widget.rs"]
mod panel;
mod spot;
mod store;
mod tray;
mod view;

use std::sync::{
    Mutex,
    atomic::{AtomicBool, Ordering::Relaxed},
};

use days_core::{Cal, Event, Repeat};
use jiff::{Span, ZonedDateTime, civil::Date};
use tauri::{AppHandle, Emitter, Manager, RunEvent, State, WebviewWindow};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};

use panel::Panel;
use serde::Deserialize;
use store::{Bar, Store};
use view::{Preview, View};

pub struct App {
    pub store: Mutex<Store>,
    pub panel: Panel,
    /// The user has turned notifications off for this app.
    pub denied: AtomicBool,
    /// One change to the waiting reminders at a time.
    reminders: Mutex<()>,
}

/// How the page has laid itself out, in its own pixels. Each system uses a part of it.
#[allow(dead_code)]
#[derive(Debug, Deserialize)]
pub struct Layout {
    pub width: f64,
    pub height: f64,
    pub panes: Vec<Pane>,
    /// Typing in the form that would be lost with the window.
    pub busy: bool,
    pub solid: bool,
    /// The widget as it lies on the Windows desktop.
    pub small: bool,
}

/// One sheet of glass, measured from the top left of the page.
#[allow(dead_code)]
#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Pane {
    pub left: f64,
    pub top: f64,
    pub width: f64,
    pub height: f64,
    pub radius: f64,
}

/// DAYSLEFT_TODAY sets another day, for looking at how the app reads on it.
pub fn today() -> Date {
    std::env::var("DAYSLEFT_TODAY").ok().and_then(|d| d.parse().ok()).unwrap_or_else(|| ZonedDateTime::now().date())
}

/// Brings the menu bar, the waiting reminders and an open panel up to date.
pub fn refresh(app: &AppHandle) {
    let handle = app.clone();
    // The reminders come first and on their own: changing the tray waits for the main thread, and
    // they must not depend on how that is doing.
    std::thread::spawn(move || {
        let app = handle;
        let state = app.state::<App>();
        let _one = state.reminders.lock().unwrap();
        let list = {
            let store = state.store.lock().unwrap();
            days_core::upcoming(&store.events, store.state.time(), ZonedDateTime::now().datetime())
        };
        match notify::set(&list) {
            Ok(()) => log::note(format!("reminders: {} set", list.len())),
            Err(e) => log::note(format!("reminders: {e}")),
        }
        state.denied.store(notify::access() == notify::Access::Denied, Relaxed);
        let _ = app.emit("changed", ());
    });
    tray::update(app, &app.state::<App>());
}

fn current(app: &AppHandle) -> View {
    let state = app.state::<App>();
    let autostart = app.autolaunch().is_enabled().unwrap_or(false);
    let store = state.store.lock().unwrap();
    view::view(&store, today(), state.denied.load(Relaxed), autostart)
}

/// Saves a change to the events and brings everything up to date.
fn change(app: &AppHandle, edit: impl FnOnce(&mut Store)) -> View {
    {
        let state = app.state::<App>();
        let mut store = state.store.lock().unwrap();
        edit(&mut store);
        store.save_events();
        store.save_state();
    }
    refresh(app);
    current(app)
}

#[tauri::command]
fn load(app: AppHandle) -> View {
    current(&app)
}

/// The event a notification was about, once.
#[tauri::command]
fn wanted_event(state: State<App>) -> Option<String> {
    state.panel.event.lock().unwrap().take()
}

#[tauri::command]
fn parse(line: &str) -> Option<Event> {
    days_core::parse(line, today())
}

#[tauri::command]
fn preview(event: Event) -> Preview {
    view::preview(&event, today())
}

/// An empty event on the day the lens is over.
#[tauri::command]
fn blank(offset: i32) -> Event {
    let day = today().saturating_add(Span::new().days(offset));
    Event { remind: vec![7, 1, 0], ..Event::default() }.moved_to(day, Cal::Solar)
}

/// The same day under another calendar or another repeat.
#[tauri::command]
fn convert(event: Event, calendar: Cal, repeat: Repeat) -> Event {
    let day = days_core::next(&event, today()).or(event.only_day()).unwrap_or(today());
    let moved = if calendar != event.calendar || repeat == Repeat::Once { event.moved_to(day, calendar) } else { event };
    Event { year: moved.year.filter(|_| repeat == Repeat::Once), repeat, ..moved }
}

#[tauri::command]
fn save(app: AppHandle, mut event: Event) -> (View, String) {
    if event.id.is_empty() {
        event.id = format!("e{}", ZonedDateTime::now().timestamp().as_millisecond());
    }
    let id = event.id.clone();
    let view = change(&app, |store| match store.events.iter_mut().find(|e| e.id == event.id) {
        Some(old) => {
            if old.name != event.name {
                event.short = None;
            }
            *old = event;
        }
        None => store.events.push(event),
    });
    (view, id)
}

#[tauri::command]
fn remove(app: AppHandle, id: &str) -> View {
    change(&app, |store| store.remove(id))
}

#[tauri::command]
fn undo(app: AppHandle) -> (View, Option<String>) {
    let mut id = None;
    let view = change(&app, |store| id = store.restore());
    (view, id)
}

/// The offer to undo has run out.
#[tauri::command]
fn forget_undo(app: AppHandle) -> View {
    app.state::<App>().store.lock().unwrap().undo = None;
    current(&app)
}

#[tauri::command]
fn pin(app: AppHandle, id: String) -> View {
    change(&app, |store| store.state.pin = Some(id))
}

#[tauri::command]
fn set(app: AppHandle, bar: Bar, hour: String, solid: bool, autostart: bool, float: bool) -> View {
    let launch = app.autolaunch();
    if launch.is_enabled().unwrap_or(false) != autostart {
        let result = if autostart { launch.enable() } else { launch.disable() };
        if let Err(e) = result {
            log::note(format!("open at login: {e}"));
        }
    }
    let view = change(&app, |store| {
        (store.state.bar, store.state.solid, store.state.float) = (bar, solid, float);
        if hour.parse::<jiff::civil::Time>().is_ok() {
            store.state.hour = hour;
        }
    });
    #[cfg(windows)]
    panel::settle(&app);
    view
}

#[tauri::command]
fn layout(window: WebviewWindow, shape: Layout) -> Result<impl serde::Serialize, String> {
    panel::layout(&window, shape).map_err(|e| {
        log::note(format!("layout: {e}"));
        e.to_string()
    })
}

#[tauri::command]
fn notification_settings() {
    notify::open_settings();
}

#[cfg(target_os = "macos")]
#[tauri::command]
fn close(app: AppHandle) {
    panel::hide(&app);
}

#[tauri::command]
fn quit(app: AppHandle) {
    app.exit(0);
}

/// The event in a daysleft://event/… address, which Windows passes on when a notification is clicked.
fn event_in(args: &[String]) -> Option<String> {
    args.iter().find_map(|a| a.strip_prefix("daysleft://event/")).map(|id| id.trim_end_matches('/').to_string())
}

/// "days-left --check" prints what the system holds for the app, then ends.
fn check() {
    println!("DaysLeft {}", env!("CARGO_PKG_VERSION"));
    println!("today: {}", days_core::date_text(today()));
    println!("notifications: {:?}", notify::access());
    match notify::waiting() {
        Ok(list) => {
            println!("waiting reminders: {}", list.len());
            list.iter().for_each(|id| println!("  {id}"));
        }
        Err(e) => println!("waiting reminders: error, {e}"),
    }
    match notify::delivered() {
        Ok(list) => println!("shown reminders: {}", list.len()),
        Err(e) => println!("shown reminders: error, {e}"),
    }
}

fn main() {
    if std::env::args().any(|a| a == "--check") {
        notify::prepare();
        return check();
    }
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, args, _| panel::open(app, event_in(&args))))
        .plugin(tauri_plugin_autostart::init(MacosLauncher::LaunchAgent, None))
        .invoke_handler(tauri::generate_handler![
            load, wanted_event, parse, preview, blank, convert, save, remove, undo, forget_undo, pin, set, layout,
            notification_settings, quit,
            #[cfg(target_os = "macos")]
            close,
            #[cfg(windows)]
            panel::desk,
            #[cfg(windows)]
            panel::wallpaper,
            #[cfg(windows)]
            panel::carry,
        ])
        .setup(|app| {
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);
            let store = Store::open(app.path().app_data_dir()?)?;
            log::start(&store.dir);
            log::note(format!("DaysLeft {} started", env!("CARGO_PKG_VERSION")));
            app.manage(App {
                store: Mutex::new(store),
                panel: Panel::default(),
                denied: AtomicBool::new(false),
                reminders: Mutex::new(()),
            });
            tray::build(app.handle())?;
            notify::start(app.handle());
            #[cfg(target_os = "macos")]
            panel::close_on_outside_click(app.handle());
            #[cfg(windows)]
            panel::start(app.handle());
            clock::start(app.handle());
            Ok(())
        })
        .on_window_event(panel::on_event)
        .build(tauri::generate_context!())
        .expect("the app could not start")
        .run(|app, event| match event {
            // The last window closing is not the end: the menu bar icon stays.
            RunEvent::ExitRequested { api, code: None, .. } => api.prevent_exit(),
            RunEvent::Exit => clock::mark_alive(app),
            // Opened again from Finder or Launchpad while it is running.
            #[cfg(target_os = "macos")]
            RunEvent::Reopen { .. } => panel::open(app, None),
            _ => {}
        });
}
