//! What the panel draws. The panel works nothing out about dates by itself.

use days_core::{Cal, Event, date_text, lunar_text, next, remaining, say, to_lunar};
use jiff::{Span, civil::Date};
use serde::Serialize;

use crate::store::{Bar, Store};

#[derive(Serialize)]
pub struct Row {
    event: Event,
    /// Days from today, negative for one that is over.
    offset: i32,
    say: String,
    date: String,
}

#[derive(Serialize)]
pub struct Day {
    title: String,
    lunar: String,
    parts: Vec<(i32, &'static str)>,
    say: String,
}

#[derive(Serialize)]
pub struct View {
    os: &'static str,
    version: &'static str,
    today: Date,
    rows: Vec<Row>,
    past: Vec<Row>,
    /// One for each day from today to the end of the strip.
    days: Vec<Day>,
    pin: Option<String>,
    bar: Bar,
    hour: String,
    solid: bool,
    float: bool,
    autostart: bool,
    denied: bool,
    undo: Option<String>,
    problem: Option<String>,
}

pub fn upcoming(store: &Store, today: Date) -> Vec<(&Event, Date)> {
    let mut list: Vec<_> = store.events.iter().filter_map(|e| Some((e, next(e, today)?))).collect();
    list.sort_by(|a, b| (a.1, &a.0.name).cmp(&(b.1, &b.0.name)));
    list
}

/// The event on the menu bar: the pinned one, or the nearest when nothing is pinned.
pub fn pinned(store: &Store, today: Date) -> Option<(&Event, Date)> {
    let list = upcoming(store, today);
    list.iter().find(|(e, _)| Some(&e.id) == store.state.pin.as_ref()).or(list.first()).copied()
}

pub fn view(store: &Store, today: Date, denied: bool, autostart: bool) -> View {
    let row = |event: &Event, date: Date| {
        let lunar = to_lunar(date).filter(|_| event.calendar == Cal::Lunar);
        Row {
            event: event.clone(),
            offset: remaining(today, date).total,
            say: say(today, date),
            date: date_text(date) + &lunar.map_or(String::new(), |l| format!(", {}/{} âm", l.day, l.month)),
        }
    };
    let rows: Vec<Row> = upcoming(store, today).into_iter().map(|(e, d)| row(e, d)).collect();
    let mut past: Vec<Row> =
        store.events.iter().filter_map(|e| Some(row(e, e.only_day().filter(|d| *d < today)?))).collect();
    past.sort_by_key(|r| -r.offset);
    let end = rows.iter().map(|r| r.offset).max().unwrap_or(0).clamp(365, 3660);
    let days = (0..=end).filter_map(|n| today.checked_add(Span::new().days(n)).ok()).map(|d| Day {
        title: date_text(d),
        lunar: lunar_text(d),
        parts: remaining(today, d).parts(),
        say: say(today, d),
    });
    View {
        os: if cfg!(windows) { "win" } else { "mac" },
        version: env!("CARGO_PKG_VERSION"),
        today,
        days: days.collect(),
        rows,
        past,
        pin: pinned(store, today).map(|(e, _)| e.id.clone()),
        bar: store.state.bar,
        hour: store.state.hour.clone(),
        solid: store.state.solid,
        float: store.state.float,
        autostart,
        denied,
        undo: store.undo.as_ref().map(|(e, _)| e.name.clone()),
        problem: store.problem.clone(),
    }
}

#[derive(Serialize)]
pub struct Preview {
    ok: bool,
    title: String,
    lines: Vec<String>,
}

pub fn preview(event: &Event, today: Date) -> Preview {
    let Some(day) = next(event, today).filter(|_| event.is_real()) else {
        let line = if event.is_real() {
            "Ngày này đã qua. Chọn ngày khác hoặc cho lặp lại."
        } else {
            "Tháng này không có ngày đó."
        };
        return Preview { ok: false, title: String::new(), lines: vec![line.into()] };
    };
    let name = if event.name.is_empty() { "Sự kiện mới" } else { &event.name };
    let repeat = match event.repeat {
        days_core::Repeat::Once => "",
        days_core::Repeat::Monthly => ", lặp hằng tháng",
        days_core::Repeat::Yearly => ", lặp hằng năm",
    };
    Preview {
        ok: true,
        title: if day == today { format!("{name} là hôm nay") } else { format!("{name} còn {}", say(today, day)) },
        lines: vec![date_text(day) + repeat, lunar_text(day)],
    }
}
