use jiff::civil::{Date, DateTime, Time};
use serde::Serialize;

use crate::{Event, date_text, lunar_text, occurrences, say};

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Reminder {
    /// The same reminder always has the same id, so setting it twice replaces it.
    pub id: String,
    pub event: String,
    pub at: DateTime,
    pub title: String,
    pub body: String,
}

/// macOS keeps a limited number of waiting notifications for an app and quietly drops the rest: 55
/// when it was measured, 64 by other accounts. The app sets the next ones as days go by.
const MOST: usize = 50;

/// Reminders due after `from`, up to and including `to`, soonest first.
pub fn between(events: &[Event], time: Time, from: DateTime, to: DateTime) -> Vec<Reminder> {
    let mut list = Vec::new();
    for event in events {
        let last = event.remind.iter().max().copied().unwrap_or(0);
        let Ok(end) = to.date().checked_add(jiff::Span::new().days(last)) else { continue };
        for day in occurrences(event, from.date(), end) {
            for &ahead in &event.remind {
                let Ok(on) = day.checked_sub(jiff::Span::new().days(ahead)) else { continue };
                let at = on.to_datetime(time);
                if at > from && at <= to {
                    list.push(reminder(event, day, ahead, on, at));
                }
            }
        }
    }
    list.sort_by(|a, b| (a.at, &a.id).cmp(&(b.at, &b.id)));
    list.dedup_by(|a, b| a.id == b.id);
    list
}

/// What to hand to the system now: the next reminders, as many as it will keep.
pub fn upcoming(events: &[Event], time: Time, now: DateTime) -> Vec<Reminder> {
    let to = now.checked_add(jiff::Span::new().days(400)).unwrap_or(DateTime::MAX);
    let mut list = between(events, time, now, to);
    list.truncate(MOST);
    list
}

fn reminder(event: &Event, day: Date, ahead: u16, on: Date, at: DateTime) -> Reminder {
    let title = match ahead {
        0 => format!("Hôm nay là {}", event.name),
        1 => format!("Ngày mai là {}", event.name),
        _ => format!("{} còn {}", event.name, say(on, day)),
    };
    let lunar = lunar_text(day).replacen("Mùng", "mùng", 1).replacen("Ngày", "ngày", 1);
    let body = [date_text(day), lunar].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", ");
    Reminder { id: format!("{}@{day}-{ahead}", event.id), event: event.id.clone(), at, title, body }
}
