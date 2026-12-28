use jiff::civil::Date;
use serde::{Deserialize, Serialize};

use crate::lunar::{days_in_month, from_lunar, from_number, months, number, to_lunar};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Cal {
    #[default]
    Solar,
    Lunar,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Repeat {
    #[default]
    Once,
    Monthly,
    Yearly,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Event {
    #[serde(default)]
    pub id: String,
    pub name: String,
    /// What the menu bar shows in place of a long name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub short: Option<String>,
    #[serde(default)]
    pub calendar: Cal,
    pub day: i8,
    pub month: i8,
    /// Only used by an event that happens once. For the lunar calendar it is the lunar year.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub year: Option<i16>,
    #[serde(default)]
    pub repeat: Repeat,
    /// Days ahead to remind on. 0 is the day itself.
    #[serde(default)]
    pub remind: Vec<u16>,
    /// Fields written by a newer version, kept so that saving here does not drop them.
    #[serde(flatten)]
    pub extra: serde_json::Map<String, serde_json::Value>,
}

fn solar(day: i8, month: i8, year: i16) -> Option<Date> {
    // 29 February falls on the 28th in a common year, and the 31st on the last day of a short month.
    Date::new(year, month, day.clamp(1, days_in_month(year, month))).ok()
}

/// The days an event falls on between two dates, both included, in order.
pub fn occurrences(event: &Event, from: Date, to: Date) -> Vec<Date> {
    let mut days: Vec<Date> = match (event.repeat, event.calendar) {
        (Repeat::Once, cal) => {
            let year = event.year.unwrap_or(from.year());
            let day = match cal {
                Cal::Solar => solar(event.day, event.month, year),
                Cal::Lunar => from_lunar(event.day, event.month, year),
            };
            day.into_iter().collect()
        }
        (Repeat::Yearly, Cal::Solar) => {
            (from.year()..=to.year()).filter_map(|y| solar(event.day, event.month, y)).collect()
        }
        // A lunar year ends in the solar year after it.
        (Repeat::Yearly, Cal::Lunar) => {
            (from.year() - 1..=to.year()).filter_map(|y| from_lunar(event.day, event.month, y)).collect()
        }
        (Repeat::Monthly, Cal::Solar) => (from.year()..=to.year())
            .flat_map(|y| (1..=12).map(move |m| (y, m)))
            .filter_map(|(y, m)| solar(event.day, m, y))
            .collect(),
        // The leap month has its own 1st and 15th, and they are kept like any other.
        (Repeat::Monthly, Cal::Lunar) => (from.year() - 1..=to.year())
            .flat_map(months)
            .filter_map(|m| from_number(m.start + event.day.clamp(1, m.length) as i32 - 1))
            .collect(),
    };
    days.retain(|d| (from..=to).contains(d));
    days
}

/// The first day an event falls on, today included. None for one that is over.
pub fn next(event: &Event, today: Date) -> Option<Date> {
    let to = match event.repeat {
        Repeat::Once => Date::MAX,
        _ => from_number(number(today) + 800)?,
    };
    occurrences(event, today, to).into_iter().next()
}

impl Event {
    /// The day of an event that happens once, past or to come.
    pub fn only_day(&self) -> Option<Date> {
        (self.repeat == Repeat::Once).then(|| occurrences(self, Date::MIN, Date::MAX).pop()).flatten()
    }

    /// Whether the day exists in some year of its calendar.
    pub fn is_real(&self) -> bool {
        let most = match (self.repeat, self.calendar) {
            (_, Cal::Lunar) => 30,
            (Repeat::Monthly, Cal::Solar) => 31,
            (Repeat::Once, Cal::Solar) => days_in_month(self.year.unwrap_or(2028), self.month),
            (Repeat::Yearly, Cal::Solar) => days_in_month(2028, self.month),
        };
        (1..=12).contains(&self.month) && (1..=most).contains(&self.day)
    }

    /// The same event set to fall on one day, for a form that switches calendar or repeat.
    pub fn moved_to(&self, date: Date, calendar: Cal) -> Event {
        let mut event = Event { calendar, ..self.clone() };
        match (calendar, to_lunar(date)) {
            (Cal::Lunar, Some(l)) => (event.day, event.month, event.year) = (l.day, l.month, Some(l.year)),
            _ => (event.day, event.month, event.year) = (date.day(), date.month(), Some(date.year())),
        }
        event
    }
}
