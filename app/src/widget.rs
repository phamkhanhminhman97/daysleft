//! The widget on the Windows desktop. It lies there small, under every other window, and opens up when
//! it is clicked. While it is open it is above the others, until the focus goes elsewhere.

use std::{
    fs,
    path::PathBuf,
    sync::{
        Mutex, OnceLock,
        atomic::{AtomicBool, Ordering::Relaxed},
    },
    thread,
    time::{Duration, Instant, SystemTime},
};

use serde::Serialize;
use tauri::{
    AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
    Window, WindowEvent, ipc::Response, window::Color,
};
use tauri_plugin_autostart::ManagerExt;
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
        System::{
            Com::{CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree},
            Registry::{HKEY, HKEY_CURRENT_USER, RegCloseKey, RegCreateKeyW},
        },
        UI::{
            Shell::{
                DWPOS_CENTER, DWPOS_FIT, DWPOS_SPAN, DWPOS_STRETCH, DWPOS_TILE, DefSubclassProc, DesktopWallpaper,
                IDesktopWallpaper, QUNS_BUSY, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN,
                SHQueryUserNotificationState, SetWindowSubclass,
            },
            WindowsAndMessaging::{
                FindWindowW, GWL_EXSTYLE, GetWindowLongW, GetWindowRect, HWND_BOTTOM, STYLESTRUCT, SWP_NOACTIVATE,
                SWP_NOMOVE, SWP_NOSIZE, SetWindowLongW, SetWindowPos, WM_DISPLAYCHANGE, WM_EXITSIZEMOVE,
                WM_SETTINGCHANGE, WM_STYLECHANGING, WS_EX_APPWINDOW, WS_EX_TOOLWINDOW,
            },
        },
    },
    core::{HSTRING, PWSTR, w},
};

use crate::{App, Layout, log::note, spot::Area};

pub const LABEL: &str = "panel";
/// The size it has until the page has measured itself, with the clear 16 pixels around the glass where
/// its shadow falls. style.css has the same numbers.
const SMALL: (f64, f64) = (308.0, 246.0);

/// For the window procedure, which Windows calls with nothing of ours at hand.
static APP: OnceLock<AppHandle> = OnceLock::new();

#[derive(Default)]
pub struct Panel {
    /// Held while the window is being created, so that there is never a second one.
    building: Mutex<()>,
    small: AtomicBool,
    /// Open and above the other windows.
    raised: AtomicBool,
    /// A film or a game has the whole screen.
    covered: AtomicBool,
    /// When it last lost the focus while it was open.
    left: Mutex<Option<Instant>>,
    desk: Mutex<Option<Desk>>,
    /// The event to open on, for the page to collect.
    pub event: Mutex<Option<String>>,
    /// Events opened by a click on their notification, which need no reminder again.
    pub clicked: Mutex<Vec<String>>,
}

/// Where the page is on the screen.
#[derive(Clone, Copy, Serialize)]
pub struct Place {
    x: i32,
    y: i32,
    scale: f64,
}

/// The screen the widget is on, and the wallpaper there.
#[derive(Clone, PartialEq, Serialize)]
pub struct Desk {
    screen: Area,
    free: Area,
    /// All screens together, for a wallpaper that spans them.
    whole: Area,
    fit: &'static str,
    colour: [u8; 3],
    picture: bool,
    #[serde(skip)]
    path: PathBuf,
    /// Windows writes the next picture of a slide show over the last one.
    #[serde(skip)]
    changed: Option<SystemTime>,
}

struct Screen {
    all: Area,
    /// Without the taskbar.
    free: Area,
    scale: f64,
}

pub fn start(app: &AppHandle) {
    let _ = APP.set(app.clone());
    // A fresh Windows account may not have this key yet, and the autostart plugin only opens it.
    let mut key = HKEY::default();
    // SAFETY: the name ends in a zero, and the key is closed once and not used after that.
    unsafe {
        let run = w!(r"Software\Microsoft\Windows\CurrentVersion\Run");
        if let Err(e) = RegCreateKeyW(HKEY_CURRENT_USER, run, &mut key).ok() {
            note(format!("open at login: {e}"));
        }
        let _ = RegCloseKey(key);
    }
    let app = app.clone();
    // A widget that floats makes way for a film or a game. Windows does not tell when one starts.
    thread::spawn(move || {
        loop {
            let state = app.state::<App>();
            let float = state.store.lock().unwrap().state.float;
            thread::sleep(Duration::from_secs(if float { 2 } else { 30 }));
            // SAFETY: a question without arguments.
            let covered = float
                && matches!(
                    unsafe { SHQueryUserNotificationState() },
                    Ok(QUNS_BUSY | QUNS_RUNNING_D3D_FULL_SCREEN | QUNS_PRESENTATION_MODE)
                );
            if state.panel.covered.swap(covered, Relaxed) != covered {
                settle(&app);
            }
        }
    });
}

/// A click on the tray icon.
pub fn toggle(app: &AppHandle) {
    // The click has just taken the focus away and made the widget small. It was meant to do that.
    if app.state::<App>().panel.left.lock().unwrap().is_some_and(|at| at.elapsed() < Duration::from_millis(400)) {
        return;
    }
    open(app, None);
}

/// Opens the widget up. The first time it puts it on the desktop, small unless there is an event to show.
pub fn open(app: &AppHandle, event: Option<String>) {
    let panel = &app.state::<App>().panel;
    panel.clicked.lock().unwrap().extend(event.clone());
    *panel.event.lock().unwrap() = event;
    let app = app.clone();
    // Never on the main thread, where creating the window would wait for that same thread.
    thread::spawn(move || {
        let state = app.state::<App>();
        let _one = state.panel.building.lock().unwrap();
        if app.get_webview_window(LABEL).is_some() {
            let _ = app.emit("open", ());
            return;
        }
        match build(&app) {
            Ok(()) => note("widget: window created"),
            Err(e) => note(format!("widget: {e}")),
        }
    });
}

fn build(app: &AppHandle) -> tauri::Result<()> {
    move_in(app);
    let mut builder = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("index.html".into()))
        .title("DaysLeft")
        .inner_size(SMALL.0, SMALL.1)
        .decorations(false)
        .transparent(true)
        // Tauri clears the white a new window starts with only for windows from its configuration file.
        .background_color(Color(0, 0, 0, 0))
        .shadow(false)
        .resizable(false)
        .minimizable(false)
        .skip_taskbar(true)
        .always_on_bottom(true)
        // On screen from the start and see-through. Showing it later would take the focus from others.
        .focused(false);
    // The page can take ten seconds to come up the first time. Until then the window is see-through but
    // still catches clicks, so it waits in its own place.
    if let Some((home, screen)) = home(app) {
        builder = builder.position(home.x as f64 / screen.scale, home.y as f64 / screen.scale);
    }
    // What belongs to the desktop stays when Windows+D clears everything else away.
    // SAFETY: only looks for a window by the name of its class.
    if let Ok(desktop) = unsafe { FindWindowW(w!("Progman"), None) } {
        builder = builder.owner_raw(desktop);
    }
    let window = builder.build()?;
    let target = window.clone();
    window.run_on_main_thread(move || {
        let Ok(hwnd) = target.hwnd() else { return };
        // SAFETY: this is the thread of the window, and setting the style again only sends it past listen.
        unsafe {
            let _ = SetWindowSubclass(hwnd, Some(listen), 1, 0);
            SetWindowLongW(hwnd, GWL_EXSTYLE, GetWindowLongW(hwnd, GWL_EXSTYLE));
            // Tauri keeps a window at the bottom once it is there, but creates it above the others.
            let _ = SetWindowPos(hwnd, Some(HWND_BOTTOM), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        }
    })
}

/// The first time on this machine: a place in the top right corner, and there again after a restart.
fn move_in(app: &AppHandle) {
    let state = app.state::<App>();
    if state.store.lock().unwrap().state.home.is_some() {
        return;
    }
    let Some(screen) = screen(app, None) else { return };
    let [width, height, gap] = [SMALL.0, SMALL.1, 4.0].map(|v| (v * screen.scale).round() as i32);
    let (x, y) = (screen.free.x + screen.free.width - width - gap, screen.free.y + gap);
    if let Err(e) = app.autolaunch().enable() {
        note(format!("open at login: {e}"));
    }
    let mut store = state.store.lock().unwrap();
    store.state.home = Some(Area { x, y, width, height });
    store.save_state();
}

/// The screen that has the middle of this area, or the main one.
fn screen(app: &AppHandle, around: Option<Area>) -> Option<Screen> {
    let area = |at: PhysicalPosition<i32>, size: PhysicalSize<u32>| Area {
        x: at.x,
        y: at.y,
        width: size.width as i32,
        height: size.height as i32,
    };
    let list = app.available_monitors().ok()?;
    let found = list.into_iter().find(|m| around.is_some_and(|a| area(*m.position(), *m.size()).holds_middle_of(a)));
    let monitor = found.or(app.primary_monitor().ok()?)?;
    let free = monitor.work_area();
    Some(Screen {
        all: area(*monitor.position(), *monitor.size()),
        free: area(free.position, free.size),
        scale: monitor.scale_factor(),
    })
}

fn home(app: &AppHandle) -> Option<(Area, Screen)> {
    let home = app.state::<App>().store.lock().unwrap().state.home;
    let screen = screen(app, home)?;
    Some((home.unwrap_or(screen.free), screen))
}

/// The page says how large it is. The answer is where that puts it on the screen.
pub fn layout(window: &WebviewWindow, shape: Layout) -> tauri::Result<Option<Place>> {
    let app = window.app_handle();
    let panel = &app.state::<App>().panel;
    let Some((home, screen)) = home(app) else { return Ok(None) };
    let [width, height] = [shape.width, shape.height].map(|v| (v * screen.scale).round() as i32);
    let at = home.resized(width, height, screen.free);
    // The place first: on a screen with another scale, Windows changes the size on arrival.
    window.set_position(PhysicalPosition::new(at.x, at.y))?;
    window.set_size(PhysicalSize::new(at.width as u32, at.height as u32))?;
    if panel.small.swap(shape.small, Relaxed) != shape.small {
        note(if shape.small { "widget: small" } else { "widget: open" });
    }
    if shape.small {
        panel.raised.store(false, Relaxed);
        settle(app);
    } else if !panel.raised.swap(true, Relaxed) {
        settle(app);
        window.set_focus()?;
    }
    Ok(Some(Place { x: at.x, y: at.y, scale: screen.scale }))
}

/// Puts the widget above the other windows or under them.
pub fn settle(app: &AppHandle) {
    let Some(window) = app.get_webview_window(LABEL) else { return };
    let state = app.state::<App>();
    let float = state.store.lock().unwrap().state.float;
    let result = if state.panel.raised.load(Relaxed) || float && !state.panel.covered.load(Relaxed) {
        window.set_always_on_bottom(false).and_then(|_| window.set_always_on_top(true))
    } else {
        window.set_always_on_top(false).and_then(|_| window.set_always_on_bottom(true))
    };
    if let Err(e) = result {
        note(format!("widget: {e}"));
    }
}

pub fn on_event(window: &Window, event: &WindowEvent) {
    let app = window.app_handle();
    let panel = &app.state::<App>().panel;
    match event {
        WindowEvent::Focused(false) if panel.raised.swap(false, Relaxed) => {
            *panel.left.lock().unwrap() = Some(Instant::now());
            settle(app);
            // The page stays open if there is something half typed in it.
            let _ = app.emit("fold", ());
        }
        WindowEvent::Moved(_) | WindowEvent::ScaleFactorChanged { .. } => {
            if let (Ok(at), Ok(scale)) = (window.inner_position(), window.scale_factor()) {
                let _ = app.emit("moved", Place { x: at.x, y: at.y, scale });
            }
        }
        // It belongs to the desktop, and goes with it when Explorer starts again.
        WindowEvent::Destroyed => {
            note("widget: window gone");
            panel.raised.store(false, Relaxed);
            let app = app.clone();
            thread::spawn(move || {
                thread::sleep(Duration::from_secs(4));
                open(&app, None);
            });
        }
        _ => {}
    }
}

/// Sees the messages of the window before Tauri does.
unsafe extern "system" fn listen(hwnd: HWND, message: u32, w: WPARAM, l: LPARAM, _: usize, _: usize) -> LRESULT {
    if message == WM_STYLECHANGING && w.0 as i32 == GWL_EXSTYLE.0 {
        // SAFETY: with this message Windows passes a STYLESTRUCT that may be changed.
        let style = unsafe { &mut *(l.0 as *mut STYLESTRUCT) };
        // Keeps the widget out of Alt+Tab.
        style.styleNew = style.styleNew & !WS_EX_APPWINDOW.0 | WS_EX_TOOLWINDOW.0;
    }
    // SAFETY: passes on what Windows has passed in.
    let answer = unsafe { DefSubclassProc(hwnd, message, w, l) };
    if let Some(app) = APP.get() {
        match message {
            WM_EXITSIZEMOVE => carried(app, hwnd),
            WM_SETTINGCHANGE | WM_DISPLAYCHANGE => look(app),
            _ => {}
        }
    }
    answer
}

/// The widget has been put down somewhere else.
fn carried(app: &AppHandle, hwnd: HWND) {
    let mut rect = RECT::default();
    // SAFETY: the window is alive, as it has just had a message.
    if unsafe { GetWindowRect(hwnd, &mut rect) }.is_err() {
        return;
    }
    let (now, state) = (area(rect), app.state::<App>());
    let Some(screen) = screen(app, Some(now)) else { return };
    let mut store = state.store.lock().unwrap();
    // An open widget goes back to the corner it was opened from.
    let old = store.state.home.unwrap_or(now);
    store.state.home =
        Some(if state.panel.small.load(Relaxed) { now } else { now.resized(old.width, old.height, screen.free) });
    store.save_state();
    drop(store);
    look(app);
}

fn area(r: RECT) -> Area {
    Area { x: r.left, y: r.top, width: r.right - r.left, height: r.bottom - r.top }
}

/// Has the page draw its glass again if the wallpaper or the screen has changed.
pub fn look(app: &AppHandle) {
    let app = app.clone();
    thread::spawn(move || {
        // Such changes come as several messages, some of them before the change is complete.
        thread::sleep(Duration::from_millis(400));
        let Some(now) = desk_now(&app) else { return };
        let old = app.state::<App>().panel.desk.lock().unwrap().replace(now.clone());
        if old.is_some_and(|old| old != now) {
            let _ = app.emit("desk", ());
        }
    });
}

fn desk_now(app: &AppHandle) -> Option<Desk> {
    let (_, screen) = home(app)?;
    let all = app.available_monitors().ok()?;
    let side = |low: fn(&tauri::Monitor) -> i32, high: fn(&tauri::Monitor) -> i32| {
        let from = all.iter().map(low).min().unwrap_or(0);
        (from, all.iter().map(high).max().unwrap_or(0) - from)
    };
    let (x, width) = side(|m| m.position().x, |m| m.position().x + m.size().width as i32);
    let (y, height) = side(|m| m.position().y, |m| m.position().y + m.size().height as i32);
    let (path, fit, colour) = wallpaper_on(screen.all).map_err(|e| note(format!("wallpaper: {e}"))).ok()?;
    let changed = fs::metadata(&path).and_then(|m| m.modified()).ok();
    let whole = Area { x, y, width, height };
    Some(Desk { screen: screen.all, free: screen.free, whole, fit, colour, picture: changed.is_some(), path, changed })
}

/// The picture on this screen, how it is laid out, and the colour around it.
fn wallpaper_on(screen: Area) -> windows::core::Result<(PathBuf, &'static str, [u8; 3])> {
    let take = |text: PWSTR| {
        // SAFETY: the calls below give away a text that ends in a zero, to be freed like this.
        unsafe {
            let copy = text.to_hstring();
            CoTaskMemFree(Some(text.0.cast()));
            copy
        }
    };
    // SAFETY: plain calls to an object that lives until the end of this function.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let desk: IDesktopWallpaper = CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL)?;
        let mut path = HSTRING::new();
        for i in 0..desk.GetMonitorDevicePathCount()? {
            let id = take(desk.GetMonitorDevicePathAt(i)?);
            // A screen that is switched off is still in the list, without a place.
            if desk.GetMonitorRECT(&id).is_ok_and(|r| area(r).holds_middle_of(screen)) {
                path = desk.GetWallpaper(&id).map(take).unwrap_or_default();
            }
        }
        let fit = match desk.GetPosition()? {
            DWPOS_CENTER => "center",
            DWPOS_TILE => "tile",
            DWPOS_STRETCH => "stretch",
            DWPOS_FIT => "fit",
            DWPOS_SPAN => "span",
            _ => "fill",
        };
        let [red, green, blue, _] = desk.GetBackgroundColor()?.0.to_le_bytes();
        Ok((PathBuf::from(path.to_os_string()), fit, [red, green, blue]))
    }
}

#[tauri::command(async)]
pub fn desk(app: AppHandle) -> Option<Desk> {
    let now = desk_now(&app);
    app.state::<App>().panel.desk.lock().unwrap().clone_from(&now);
    now
}

/// The picture itself, or the copy Windows keeps of it as a JPEG.
#[tauri::command(async)]
pub fn wallpaper(app: AppHandle, copy: bool) -> Result<Response, String> {
    let path = if copy {
        app.path().data_dir().map_err(|e| e.to_string())?.join(r"Microsoft\Windows\Themes\TranscodedWallpaper")
    } else {
        app.state::<App>().panel.desk.lock().unwrap().as_ref().map(|d| d.path.clone()).unwrap_or_default()
    };
    fs::read(path).map(Response::new).map_err(|e| {
        note(format!("wallpaper: {e}"));
        e.to_string()
    })
}

/// The pointer has taken hold of the widget and moves on.
#[tauri::command]
pub fn carry(window: WebviewWindow) {
    if let Err(e) = window.start_dragging() {
        note(format!("widget: {e}"));
    }
}
