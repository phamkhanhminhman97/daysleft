//! The Vietnamese wording of dates and of the time left.

use jiff::{Unit, civil::Date};
use serde::Serialize;

use crate::lunar::to_lunar;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Remaining {
    pub years: i32,
    pub months: i32,
    pub days: i32,
    pub total: i32,
}

/// Whole calendar months first, then the days left over. 28/12 to 6/2 is 1 month and 9 days.
pub fn remaining(today: Date, date: Date) -> Remaining {
    let total = today.until(date).map_or(0, |s| s.get_days());
    let span = today.until((Unit::Year, date)).unwrap_or_default();
    Remaining { years: span.get_years() as i32, months: span.get_months(), days: span.get_days(), total }
}

impl Remaining {
    pub fn parts(&self) -> Vec<(i32, &'static str)> {
        [(self.years, "năm"), (self.months, "tháng"), (self.days, "ngày")].into_iter().filter(|p| p.0 != 0).collect()
    }
}

/// "1 tháng 9 ngày", or "hôm nay".
pub fn say(today: Date, date: Date) -> String {
    if today == date {
        return "hôm nay".into();
    }
    remaining(today, date).parts().iter().map(|(n, unit)| format!("{n} {unit}")).collect::<Vec<_>>().join(" ")
}

const WEEKDAYS: [&str; 7] = ["Thứ Hai", "Thứ Ba", "Thứ Tư", "Thứ Năm", "Thứ Sáu", "Thứ Bảy", "Chủ Nhật"];

/// "Thứ Bảy 6/2/2027"
pub fn date_text(date: Date) -> String {
    let weekday = WEEKDAYS[date.weekday().to_monday_zero_offset() as usize];
    format!("{weekday} {}/{}/{}", date.day(), date.month(), date.year())
}

/// "Mùng 1 tháng Giêng âm lịch". Empty outside the years the table covers.
pub fn lunar_text(date: Date) -> String {
    let Some(l) = to_lunar(date) else { return String::new() };
    let day = if l.day <= 10 { "Mùng" } else { "Ngày" };
    let month = match l.month {
        1 => "Giêng".into(),
        12 => "Chạp".into(),
        m => m.to_string(),
    };
    format!("{day} {} tháng {month}{} âm lịch", l.day, if l.leap { " nhuận" } else { "" })
}
