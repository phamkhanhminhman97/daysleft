//! One line of Vietnamese to an event: "Giỗ bà nội 12/3 âm", "Cúng rằm hằng tháng".

use jiff::civil::Date;
use unicode_normalization::UnicodeNormalization;

use crate::{Cal, Event, Repeat, next};

#[derive(Default)]
struct Found {
    day: i8,
    month: Option<i8>,
    year: Option<i16>,
    calendar: Option<Cal>,
    repeat: Option<Repeat>,
}

/// None when the line names no day, or one that does not exist such as 31/2.
pub fn parse(line: &str, today: Date) -> Option<Event> {
    let line: String = line.nfc().collect();
    let words: Vec<&str> = line.split_whitespace().collect();
    let low: Vec<String> = words
        .iter()
        .map(|w| w.to_lowercase().trim_matches([',', ';', ':', '.', '(', ')']).to_string())
        .collect();
    let at = |i: usize| low.get(i).map_or("", String::as_str);
    let mut used = vec![false; words.len()];
    let mut found = Found::default();

    for i in 0..words.len() {
        if matches!(at(i), "hằng" | "hàng" | "mỗi") && matches!(at(i + 1), "tháng" | "năm") {
            found.repeat = Some(if at(i + 1) == "tháng" { Repeat::Monthly } else { Repeat::Yearly });
            used[i..=i + 1].fill(true);
        }
    }

    let mut after = None;
    for i in 0..words.len() {
        if let Some(end) = day_at(&low, i, today, &mut found) {
            // "Rằm" and "mùng 1" are part of what the day is called, so they stay in the name.
            if !(at(i) == "rằm" || matches!(at(i), "mùng" | "mồng") && found.month.is_none()) {
                used[i..end].fill(true);
            }
            after = Some(end);
            break;
        }
    }
    let mut i = after?;
    let calendar = match at(i) {
        "âm" | "al" => Some(Cal::Lunar),
        "dương" | "dl" => Some(Cal::Solar),
        _ => None,
    };
    if calendar.is_some() {
        found.calendar = calendar;
        let end = if at(i + 1) == "lịch" { i + 2 } else { i + 1 };
        used[i..end].fill(true);
        i = end;
    } else if low.windows(2).any(|w| w[0] == "âm" && w[1] == "lịch") {
        found.calendar = Some(Cal::Lunar);
    }
    let y = if at(i) == "năm" { i + 1 } else { i };
    if found.year.is_none()
        && let Some(year) = year(at(y))
    {
        found.year = Some(year);
        used[i..=y].fill(true);
    }

    let has = |phrase: &str| format!(" {} ", low.join(" ")).contains(&format!(" {phrase} "));
    let calendar = found.calendar.unwrap_or(if has("giỗ") { Cal::Lunar } else { Cal::Solar });
    let repeat = found.repeat.unwrap_or(if found.year.is_some() {
        Repeat::Once
    } else if calendar == Cal::Lunar || ["giỗ", "sinh nhật", "kỷ niệm", "kỉ niệm"].into_iter().any(has) {
        Repeat::Yearly
    } else {
        Repeat::Once
    });

    let name: Vec<&str> = words.iter().zip(&used).filter(|(_, used)| !**used).map(|(w, _)| *w).collect();
    let name = name.join(" ");
    let name = name.trim_matches([' ', ',', ';', ':', '-']);
    let mut letters = name.chars();
    let name = letters.next().map(|c| c.to_uppercase().chain(letters).collect()).unwrap_or_default();

    let mut event = Event {
        name,
        calendar,
        day: found.day,
        month: found.month.unwrap_or(1),
        repeat,
        year: found.year.filter(|_| repeat == Repeat::Once),
        remind: vec![7, 1, 0],
        ..Event::default()
    };
    if !event.is_real() {
        return None;
    }
    if repeat == Repeat::Once && event.year.is_none() {
        // No year was given, so it is the next time the day comes round.
        let day = next(&Event { repeat: Repeat::Yearly, ..event.clone() }, today)?;
        event = event.moved_to(day, calendar);
    }
    Some(event)
}

/// Reads a day that starts at word `i`. Returns the word after it.
fn day_at(low: &[String], i: usize, today: Date, found: &mut Found) -> Option<usize> {
    let at = |i: usize| low.get(i).map_or("", String::as_str);
    let mung = |w: &str| matches!(w, "mùng" | "mồng");
    if at(i) == "rằm" {
        found.day = 15;
        found.calendar = Some(Cal::Lunar);
        if at(i + 1) == "tháng"
            && let Some(m) = month(at(i + 2))
        {
            found.month = Some(m);
            return Some(i + 3);
        }
        found.repeat.get_or_insert(Repeat::Monthly);
        return Some(i + 1);
    }
    if at(i) == "ngày" && at(i + 1) == "mai" {
        return relative(today, 1, found).then_some(i + 2);
    }
    let later = at(i) == "sau";
    let j = if later { i + 1 } else { i };
    if at(j + 1) == "ngày"
        && (later || at(j + 2) == "nữa")
        && let Ok(n) = at(j).parse::<i32>()
    {
        return relative(today, n, found).then_some(if at(j + 2) == "nữa" { j + 3 } else { j + 2 });
    }
    let named = mung(at(i)) || at(i) == "ngày";
    let j = if named { i + 1 } else { i };
    if mung(at(i)) && (numbers(at(j)).is_some() || at(j).parse::<i8>().is_ok()) {
        found.calendar = Some(Cal::Lunar);
    }
    if let Some((day, month, year)) = numbers(at(j)) {
        (found.day, found.month, found.year) = (day, Some(month), year);
        return Some(j + 1);
    }
    let day = at(j).parse::<i8>().ok().filter(|_| at(j).len() <= 2)?;
    if at(j + 1) == "tháng"
        && let Some(m) = month(at(j + 2))
    {
        (found.day, found.month) = (day, Some(m));
        if matches!(at(j + 2), "giêng" | "chạp") {
            found.calendar = Some(Cal::Lunar);
        }
        return Some(j + 3);
    }
    if mung(at(i)) {
        found.day = day;
        found.repeat.get_or_insert(Repeat::Monthly);
        return Some(j + 1);
    }
    if named && found.repeat == Some(Repeat::Monthly) {
        found.day = day;
        return Some(j + 1);
    }
    None
}

fn relative(today: Date, days: i32, found: &mut Found) -> bool {
    let Ok(day) = today.checked_add(jiff::Span::new().days(days.clamp(0, 3660))) else { return false };
    (found.day, found.month, found.year) = (day.day(), Some(day.month()), Some(day.year()));
    found.calendar = Some(Cal::Solar);
    true
}

fn month(word: &str) -> Option<i8> {
    match word {
        "giêng" => Some(1),
        "chạp" => Some(12),
        _ => word.parse().ok().filter(|m| (1..=12).contains(m)),
    }
}

fn year(word: &str) -> Option<i16> {
    word.parse().ok().filter(|y| (2000..=2100).contains(y) && word.len() == 4)
}

/// "12/3", "12-3", "12.3" or "12/3/2027"
fn numbers(word: &str) -> Option<(i8, i8, Option<i16>)> {
    let parts: Vec<&str> = word.split(['/', '-', '.']).collect();
    let short = |w: &str| w.parse::<i8>().ok().filter(|_| w.len() <= 2);
    match parts[..] {
        [d, m] => Some((short(d)?, short(m)?, None)),
        [d, m, y] => Some((short(d)?, short(m)?, Some(year(y)?))),
        _ => None,
    }
}
