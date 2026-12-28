//! The Vietnamese lunar calendar, read from a table worked out for UTC+7.

use jiff::civil::Date;
use serde::Serialize;

use crate::table::{FIRST_YEAR, YEARS};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Lunar {
    pub day: i8,
    pub month: i8,
    pub year: i16,
    pub leap: bool,
}

const EPOCH: Date = jiff::civil::date(1970, 1, 1);

pub(crate) fn number(date: Date) -> i32 {
    // The unit asked for is days, so this only fails outside the range of Date itself.
    EPOCH.until(date).map_or(0, |span| span.get_days())
}

pub(crate) fn from_number(number: i32) -> Option<Date> {
    EPOCH.checked_add(jiff::Span::new().try_days(number).ok()?).ok()
}

/// A month of a lunar year: its number, whether it is the leap one, its first day and its length.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Month {
    pub month: i8,
    pub leap: bool,
    pub start: i32,
    pub length: i8,
}

pub(crate) fn months(year: i16) -> Vec<Month> {
    let Some(&(mut start, leap, bits)) = usize::try_from(year - FIRST_YEAR).ok().and_then(|i| YEARS.get(i)) else {
        return Vec::new();
    };
    let leap = leap as i8;
    let mut list = Vec::with_capacity(13);
    let (mut month, mut is_leap) = (1, false);
    for i in 0..if leap > 0 { 13 } else { 12 } {
        let length = if bits >> i & 1 == 1 { 30 } else { 29 };
        list.push(Month { month, leap: is_leap, start, length });
        start += length as i32;
        if month == leap && !is_leap {
            is_leap = true;
        } else {
            is_leap = false;
            month += 1;
        }
    }
    list
}

/// None outside the years the table covers, 1968 to 2100.
pub fn to_lunar(date: Date) -> Option<Lunar> {
    let n = number(date);
    [date.year(), date.year() - 1].into_iter().find_map(|year| {
        let m = months(year).into_iter().find(|m| (m.start..m.start + m.length as i32).contains(&n))?;
        Some(Lunar { day: (n - m.start + 1) as i8, month: m.month, year, leap: m.leap })
    })
}

/// The day a lunar date falls on, in the ordinary month and never the leap one. Day 30 of a month
/// that has 29 days is its last day, so that an anniversary kept on the 30th is never skipped.
pub fn from_lunar(day: i8, month: i8, year: i16) -> Option<Date> {
    let m = months(year).into_iter().find(|m| m.month == month && !m.leap)?;
    from_number(m.start + day.clamp(1, m.length) as i32 - 1)
}

pub fn days_in_month(year: i16, month: i8) -> i8 {
    Date::new(year, month, 1).map_or(31, |d| d.days_in_month())
}
