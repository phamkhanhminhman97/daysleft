//! The panel under the menu bar icon. Its window exists only while it is in use: hidden for a
//! while, it is closed and the web view's memory goes back to the system.

use std::{
    sync::{
        Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering::Relaxed},
    },
    thread,
    time::{Duration, Instant},
};

use serde::Deserialize;
use tauri::{
    AppHandle, Emitter, LogicalSize, Manager, PhysicalPosition, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
};

use crate::{App, log::note, tray};

pub const LABEL: &str = "panel";
/// Clear space around the glass on a Mac, where its shadow falls. style.css has the same numbers.
const MARGIN: f64 = if cfg!(target_os = "macos") { 24.0 } else { 0.0 };
const WIDTH: f64 = 372.0 + 2.0 * MARGIN;
const KEEP: Duration = Duration::from_secs(20);

#[derive(Default)]
pub struct Panel {
    /// The panel should be on screen as soon as the page has drawn itself.
    wanted: AtomicBool,
    /// Held while the window is being created, so that there is never a second one.
    building: Mutex<()>,
    /// Goes up each time the panel opens or closes, so that a late clean-up knows it is late.
    turn: AtomicU64,
    /// Typing in the form that would be lost with the window.
    busy: AtomicBool,
    hidden: Mutex<Option<Instant>>,
    /// The event to open on, for the page to collect.
    pub event: Mutex<Option<String>>,
    /// Events opened by a click on their notification, which need no reminder again.
    pub clicked: Mutex<Vec<String>>,
}

/// One sheet of glass, measured from the top left of the page.
#[derive(Clone, Copy, Debug, Deserialize)]
#[cfg_attr(windows, allow(dead_code))]
pub struct Pane {
    pub left: f64,
    pub top: f64,
    pub width: f64,
    pub height: f64,
    pub radius: f64,
}

pub fn toggle(app: &AppHandle) {
    let panel = &app.state::<App>().panel;
    if panel.wanted.load(Relaxed) {
        return hide(app);
    }
    // The click that took the focus away has just closed the panel. It was meant to close it.
    if panel.hidden.lock().unwrap().is_some_and(|at| at.elapsed() < Duration::from_millis(300)) {
        return;
    }
    open(app, None);
}

pub fn open(app: &AppHandle, event: Option<String>) {
    let panel = &app.state::<App>().panel;
    panel.turn.fetch_add(1, Relaxed);
    panel.wanted.store(true, Relaxed);
    panel.clicked.lock().unwrap().extend(event.clone());
    *panel.event.lock().unwrap() = event;
    let app = app.clone();
    // Never on the main thread: on Windows it would wait there for a web view that needs that same
    // thread to come into being. Tauri says so in its documentation of WebviewWindowBuilder.
    thread::spawn(move || {
        let state = app.state::<App>();
        let _one = state.panel.building.lock().unwrap();
        if app.get_webview_window(LABEL).is_some() {
            // The page draws the current day again and answers with its layout, which shows it.
            let _ = app.emit("open", ());
            return;
        }
        match build(&app) {
            Ok(_) => note("panel: window created"),
            Err(e) => note(format!("panel: {e}")),
        }
    });
}

fn build(app: &AppHandle) -> tauri::Result<WebviewWindow> {
    let builder = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("index.html".into()))
        .title("DaysLeft")
        .inner_size(WIDTH, 560.0)
        .decorations(false)
        .transparent(true)
        .resizable(false)
        .always_on_top(true)
        .visible_on_all_workspaces(true)
        .skip_taskbar(true)
        // On a Mac the glass brings its own shadow, and the window would add a square one to it.
        .shadow(cfg!(windows))
        .visible(false)
        .theme(theme());
    // Tauri clears the white a new window starts with only for windows from its configuration file.
    // Left alone, it lies between the page and the Acrylic behind it.
    #[cfg(windows)]
    let builder = builder.background_color(tauri::window::Color(0, 0, 0, 0));
    let window = builder.build()?;
    #[cfg(windows)]
    dress(&window);
    Ok(window)
}

/// DAYSLEFT_THEME=dark or light, for looking at the other one. Otherwise the system decides.
fn theme() -> Option<tauri::Theme> {
    match std::env::var("DAYSLEFT_THEME").as_deref() {
        Ok("dark") => Some(tauri::Theme::Dark),
        Ok("light") => Some(tauri::Theme::Light),
        _ => None,
    }
}

pub fn hide(app: &AppHandle) {
    let panel = &app.state::<App>().panel;
    if !panel.wanted.swap(false, Relaxed) {
        return;
    }
    note("panel: hidden");
    let turn = panel.turn.fetch_add(1, Relaxed) + 1;
    *panel.hidden.lock().unwrap() = Some(Instant::now());
    if let Some(window) = app.get_webview_window(LABEL) {
        let _ = window.hide();
    }
    let app = app.clone();
    thread::spawn(move || {
        thread::sleep(KEEP);
        let panel = &app.state::<App>().panel;
        if panel.turn.load(Relaxed) == turn
            && !panel.busy.load(Relaxed)
            && let Some(window) = app.get_webview_window(LABEL)
        {
            let _ = window.destroy();
        }
    });
}

/// Closes the panel on a click in another app. Losing the focus closes it as well, but macOS does
/// not always give the focus to an app that lives on the menu bar.
#[cfg(target_os = "macos")]
pub fn close_on_outside_click(app: &AppHandle) {
    use objc2_app_kit::{NSEvent, NSEventMask};

    let app = app.clone();
    let click = block2::RcBlock::new(move |_: std::ptr::NonNull<NSEvent>| hide(&app));
    let mask = NSEventMask::LeftMouseDown | NSEventMask::RightMouseDown;
    // It listens for as long as the app runs. Clicks need no permission, unlike keys.
    std::mem::forget(NSEvent::addGlobalMonitorForEventsMatchingMask_handler(mask, &click));
}

/// The page says how tall it is and where its sheets of glass go. The first time after opening,
/// that also means it has something to show.
pub fn layout(window: &WebviewWindow, height: f64, panes: Vec<Pane>, busy: bool, solid: bool) -> tauri::Result<()> {
    let app = window.app_handle();
    let panel = &app.state::<App>().panel;
    panel.busy.store(busy, Relaxed);
    window.set_size(LogicalSize::new(WIDTH, height))?;
    place(window, height)?;
    glass(window, height, panes, solid)?;
    if panel.wanted.load(Relaxed) && !window.is_visible()? {
        window.show()?;
        note("panel: shown");
        window.set_focus()?;
    }
    Ok(())
}

#[cfg(target_os = "macos")]
fn place(window: &WebviewWindow, _height: f64) -> tauri::Result<()> {
    let app = window.app_handle();
    let Some(rect) = app.tray_by_id(tray::ID).and_then(|t| t.rect().ok().flatten()) else { return Ok(()) };
    let at = rect.position.to_physical::<f64>(1.0);
    let size = rect.size.to_physical::<f64>(1.0);
    let middle = at.x + size.width / 2.0;
    let Some(monitor) = app.monitor_from_point(middle, at.y + 1.0)?.or(window.primary_monitor()?) else {
        return Ok(());
    };
    let scale = monitor.scale_factor();
    let (left, wide) = (monitor.position().x as f64, monitor.size().width as f64);
    let margin = (8.0 - MARGIN) * scale;
    let x = (middle - WIDTH * scale / 2.0).clamp(left + margin, left + wide - WIDTH * scale - margin);
    window.set_position(PhysicalPosition::new(x, at.y + size.height))
}

#[cfg(windows)]
fn place(window: &WebviewWindow, height: f64) -> tauri::Result<()> {
    let _ = tray::ID;
    let Some(monitor) = window.primary_monitor()? else { return Ok(()) };
    let scale = monitor.scale_factor();
    let area = monitor.work_area();
    let margin = 12.0 * scale;
    // The window reaches a little past what is drawn of it, by an edge that nobody sees.
    let edge = (window.inner_position()?.x - window.outer_position()?.x) as f64;
    let x = area.position.x as f64 + area.size.width as f64 - WIDTH * scale - margin - edge;
    let y = area.position.y as f64 + area.size.height as f64 - height * scale - margin;
    window.set_position(PhysicalPosition::new(x, y.max(area.position.y as f64)))
}

#[cfg(windows)]
fn glass(window: &WebviewWindow, _height: f64, _panes: Vec<Pane>, solid: bool) -> tauri::Result<()> {
    use tauri::window::{Effect, EffectsBuilder};
    // One backdrop for the whole window is all Windows draws, so the page keeps to one sheet.
    let effects = (!solid).then(|| EffectsBuilder::new().effect(Effect::Acrylic).build());
    window.set_effects(effects)
}

/// Rounds the corners the way Windows 11 does for its own flyouts, and turns off the fade of new
/// windows, during which a see-through web view flashes white.
#[cfg(windows)]
fn dress(window: &WebviewWindow) {
    use windows::Win32::{
        Foundation::HWND,
        Graphics::Dwm::{
            DWMWA_TRANSITIONS_FORCEDISABLED, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DwmSetWindowAttribute,
        },
    };
    let Ok(hwnd) = window.hwnd() else { return };
    for (attribute, value) in [(DWMWA_TRANSITIONS_FORCEDISABLED, 1), (DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND.0)] {
        // SAFETY: both attributes take four bytes, and the pointer and size describe an i32.
        let _ = unsafe {
            DwmSetWindowAttribute(HWND(hwnd.0), attribute, (&raw const value).cast(), size_of::<i32>() as u32)
        };
    }
}

#[cfg(target_os = "macos")]
fn glass(window: &WebviewWindow, height: f64, panes: Vec<Pane>, solid: bool) -> tauri::Result<()> {
    let target = window.clone();
    window.run_on_main_thread(move || {
        if let Ok(ns_window) = target.ns_window() {
            // SAFETY: tao owns the window and it is alive, and this runs on the main thread.
            let ns_window = unsafe { &*ns_window.cast::<objc2_app_kit::NSWindow>() };
            sheets::set(ns_window, height, &panes, solid);
        }
    })
}

#[cfg(target_os = "macos")]
mod sheets {
    use std::cell::RefCell;

    use objc2::{MainThreadMarker, MainThreadOnly, rc::Retained, runtime::AnyClass};
    use objc2_app_kit::*;
    use objc2_foundation::{NSPoint, NSRect, NSSize};

    use super::Pane;

    thread_local! {
        /// The window the sheets belong to, by address, and the sheets.
        static SHEETS: RefCell<(usize, Vec<Retained<NSView>>)> = const { RefCell::new((0, Vec::new())) };
    }

    pub fn set(window: &NSWindow, height: f64, panes: &[Pane], solid: bool) {
        let Some(mtm) = MainThreadMarker::new() else { return };
        let Some(content) = window.contentView() else { return };
        SHEETS.with_borrow_mut(|(owner, sheets)| {
            let address = window as *const NSWindow as usize;
            if *owner != address || sheets.len() != panes.len() || sheets.iter().any(|s| s.window().is_none()) {
                sheets.iter().for_each(|s| s.removeFromSuperview());
                *sheets = panes.iter().map(|_| sheet(mtm)).collect();
                *owner = address;
                for sheet in sheets.iter() {
                    // Below the web view, which is see-through where the page draws nothing.
                    content.addSubview_positioned_relativeTo(sheet, NSWindowOrderingMode::Below, None);
                }
            }
            for (sheet, pane) in sheets.iter().zip(panes) {
                let y = if content.isFlipped() { pane.top } else { height - pane.top - pane.height };
                sheet.setFrame(NSRect::new(NSPoint::new(pane.left, y), NSSize::new(pane.width, pane.height)));
                round(sheet, pane.radius);
                sheet.setHidden(solid);
            }
        });
        window.invalidateShadow();
    }

    fn sheet(mtm: MainThreadMarker) -> Retained<NSView> {
        // Liquid Glass came with macOS 26. Before that, the frosted material popovers use.
        if AnyClass::get(c"NSGlassEffectView").is_some() {
            let glass = NSGlassEffectView::initWithFrame(NSGlassEffectView::alloc(mtm), NSRect::ZERO);
            glass.setStyle(NSGlassEffectViewStyle::Regular);
            return Retained::into_super(glass);
        }
        let frost = NSVisualEffectView::initWithFrame(NSVisualEffectView::alloc(mtm), NSRect::ZERO);
        frost.setMaterial(NSVisualEffectMaterial::Popover);
        frost.setBlendingMode(NSVisualEffectBlendingMode::BehindWindow);
        frost.setState(NSVisualEffectState::Active);
        Retained::into_super(frost)
    }

    fn round(view: &NSView, radius: f64) {
        if let Some(glass) = view.downcast_ref::<NSGlassEffectView>() {
            glass.setCornerRadius(radius);
        } else if let Some(frost) = view.downcast_ref::<NSVisualEffectView>() {
            // The material is cut to shape by a mask that stretches between its corners.
            let side = radius * 2.0 + 1.0;
            let shape = block2::RcBlock::new(move |rect: NSRect| {
                NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(rect, radius, radius).fill();
                objc2::runtime::Bool::YES
            });
            let mask = NSImage::imageWithSize_flipped_drawingHandler(NSSize::new(side, side), false, &shape);
            mask.setCapInsets(objc2_foundation::NSEdgeInsets { top: radius, left: radius, bottom: radius, right: radius });
            mask.setResizingMode(NSImageResizingMode::Stretch);
            frost.setMaskImage(Some(&mask));
        }
    }
}
