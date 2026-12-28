use tauri::{
    AppHandle,
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
};

use days_core::{remaining, say};
use jiff::civil::Date;

use crate::{
    App, panel,
    store::{Bar, Store},
    today, view,
};

pub const ID: &str = "main";

pub fn build(app: &AppHandle) -> tauri::Result<()> {
    let menu = Menu::with_items(
        app,
        &[
            &MenuItem::with_id(app, "open", "Mở DaysLeft", true, None::<&str>)?,
            &PredefinedMenuItem::separator(app)?,
            &MenuItem::with_id(app, "quit", "Thoát DaysLeft", true, None::<&str>)?,
        ],
    )?;
    let tray = TrayIconBuilder::with_id(ID).menu(&menu).show_menu_on_left_click(false);
    #[cfg(windows)]
    let tray = tray.icon(number_icon(0));
    #[cfg(not(windows))]
    let tray = tray.title("DaysLeft");
    tray.on_menu_event(|app, event| match event.id.as_ref() {
        "open" => panel::open(app, None),
        "quit" => crate::quit(app.clone()),
        _ => {}
    })
    .on_tray_icon_event(|tray, event| {
        if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
            panel::toggle(tray.app_handle());
        }
    })
    .build(app)?;
    Ok(())
}

/// Shows the pinned event: as words on the menu bar, as a number of days on the Windows taskbar,
/// which has no room for words.
pub fn update(app: &AppHandle, state: &App) {
    let Some(tray) = app.tray_by_id(ID) else { return };
    // The tray is changed on the main thread, which may be waiting for the store. So the store is
    // let go before the tray is touched.
    let label = {
        let store = state.store.lock().unwrap();
        label(&store, today())
    };
    #[cfg(not(windows))]
    let _ = tray.set_title(Some(label.0));
    #[cfg(windows)]
    {
        let _ = tray.set_tooltip(Some(label.0));
        let _ = tray.set_icon(Some(number_icon(label.1)));
    }
}

/// The words for the pinned event and its number of days.
fn label(store: &Store, today: Date) -> (String, i32) {
    let Some((event, date)) = view::pinned(store, today) else { return ("DaysLeft".into(), 0) };
    let (left, days) = (say(today, date), remaining(today, date).total);
    let name = short(event.short.as_deref().unwrap_or(&event.name));
    let words = match store.state.bar {
        Bar::Time if cfg!(not(windows)) => left,
        Bar::Days if cfg!(not(windows)) => format!("{days} ngày"),
        _ => format!("{name} {left}"),
    };
    (words, days)
}

/// The menu bar and the Windows tooltip have little room.
fn short(name: &str) -> String {
    if name.chars().count() <= 22 { name.into() } else { name.chars().take(21).collect::<String>() + "…" }
}

/// A red tile with the number of days on it, drawn from strokes so that no font is needed.
#[cfg(any(windows, test))]
pub fn number_icon(days: i32) -> tauri::image::Image<'static> {
    const SIZE: usize = 32;
    let text = days.clamp(0, 999).to_string();
    let count = text.len() as f32;
    let (height, gap) = if count > 2.0 { (15.0, 1.6) } else { (19.0, 2.6) };
    let width = ((27.0 - gap * (count - 1.0)) / count).min(height * 0.56);
    let thick = if count > 2.0 { 1.35 } else { 1.75 };
    let left = (SIZE as f32 - width * count - gap * (count - 1.0)) / 2.0;
    let top = (SIZE as f32 - height) / 2.0;
    let mut lines = Vec::new();
    for (i, digit) in text.bytes().enumerate() {
        let x = left + i as f32 * (width + gap);
        for path in strokes(digit - b'0') {
            for pair in path.windows(2) {
                let place = |(px, py): (f32, f32)| {
                    (x + thick + px * (width - 2.0 * thick), top + thick + py * (height - 2.0 * thick))
                };
                lines.push((place(pair[0]), place(pair[1])));
            }
        }
    }
    let mut pixels = Vec::with_capacity(SIZE * SIZE * 4);
    for y in 0..SIZE {
        for x in 0..SIZE {
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            let (qx, qy) = ((px - 16.0).abs() - 9.0, (py - 16.0).abs() - 9.0);
            let tile = 7.0 - qx.max(0.0).hypot(qy.max(0.0)) - qx.max(qy).min(0.0);
            let ink = lines.iter().map(|l| distance((px, py), *l)).fold(f32::MAX, f32::min);
            let ink = (thick - ink + 0.5).clamp(0.0, 1.0);
            let blend = |back: f32| (back + (255.0 - back) * ink) as u8;
            pixels.extend([blend(184.0), blend(30.0), blend(44.0), ((tile + 0.5).clamp(0.0, 1.0) * 255.0) as u8]);
        }
    }
    tauri::image::Image::new_owned(pixels, SIZE as u32, SIZE as u32)
}

#[cfg(any(windows, test))]
fn distance(p: (f32, f32), (a, b): ((f32, f32), (f32, f32))) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let t = (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
    (p.0 - a.0 - t * dx).hypot(p.1 - a.1 - t * dy)
}

/// Each digit as lines through a box that runs from 0 to 1 both ways, y down.
#[cfg(any(windows, test))]
fn strokes(digit: u8) -> &'static [&'static [(f32, f32)]] {
    match digit {
        0 => &[&[(0.3, 0.0), (0.7, 0.0), (1.0, 0.2), (1.0, 0.8), (0.7, 1.0), (0.3, 1.0), (0.0, 0.8), (0.0, 0.2), (0.3, 0.0)]],
        1 => &[&[(0.15, 0.2), (0.6, 0.0), (0.6, 1.0)]],
        2 => &[&[(0.0, 0.2), (0.3, 0.0), (0.7, 0.0), (1.0, 0.18), (1.0, 0.38), (0.0, 1.0), (1.0, 1.0)]],
        3 => &[
            &[(0.0, 0.12), (0.3, 0.0), (0.7, 0.0), (1.0, 0.15), (1.0, 0.33), (0.7, 0.48), (0.35, 0.48)],
            &[(0.7, 0.48), (1.0, 0.64), (1.0, 0.85), (0.7, 1.0), (0.3, 1.0), (0.0, 0.88)],
        ],
        4 => &[&[(0.75, 1.0), (0.75, 0.0), (0.0, 0.7), (1.0, 0.7)]],
        5 => &[&[(0.95, 0.0), (0.1, 0.0), (0.05, 0.45), (0.65, 0.4), (1.0, 0.58), (1.0, 0.82), (0.7, 1.0), (0.3, 1.0), (0.0, 0.88)]],
        6 => &[&[(0.85, 0.0), (0.4, 0.1), (0.0, 0.5), (0.0, 0.8), (0.3, 1.0), (0.7, 1.0), (1.0, 0.82), (1.0, 0.6), (0.7, 0.42), (0.3, 0.42), (0.0, 0.6)]],
        7 => &[&[(0.0, 0.0), (1.0, 0.0), (0.4, 1.0)]],
        8 => &[
            &[(0.3, 0.0), (0.7, 0.0), (0.95, 0.15), (0.95, 0.33), (0.7, 0.47), (0.3, 0.47), (0.05, 0.33), (0.05, 0.15), (0.3, 0.0)],
            &[(0.3, 0.47), (0.0, 0.65), (0.0, 0.84), (0.3, 1.0), (0.7, 1.0), (1.0, 0.84), (1.0, 0.65), (0.7, 0.47)],
        ],
        _ => &[&[(0.15, 1.0), (0.6, 0.9), (1.0, 0.5), (1.0, 0.2), (0.7, 0.0), (0.3, 0.0), (0.0, 0.18), (0.0, 0.4), (0.3, 0.58), (0.7, 0.58), (1.0, 0.4)]],
    }
}

#[cfg(test)]
mod tests {
    /// Writes the tiles as raw RGBA to the folder in DAYSLEFT_ICONS, to be looked at.
    #[test]
    fn numbers_are_drawn() {
        for days in [0, 7, 40, 88, 136, 259, 999] {
            let icon = super::number_icon(days);
            assert_eq!(icon.rgba().len(), 32 * 32 * 4);
            assert!(icon.rgba().chunks(4).filter(|p| p[1] > 200).count() > 30, "{days}");
            if let Some(dir) = std::env::var_os("DAYSLEFT_ICONS") {
                std::fs::write(std::path::Path::new(&dir).join(format!("{days:03}.rgba")), icon.rgba()).unwrap();
            }
        }
    }
}
