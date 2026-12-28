use days_core::*;
use jiff::civil::{Date, date, time};

const TODAY: Date = date(2026, 12, 28);

fn event(calendar: Cal, day: i8, month: i8, repeat: Repeat) -> Event {
    Event { id: "x".into(), name: "Thử".into(), calendar, day, month, repeat, remind: vec![7, 1, 0], ..Event::default() }
}

#[test]
fn tet_is_one_month_and_nine_days_away() {
    let tet = from_lunar(1, 1, 2027).unwrap();
    assert_eq!(tet, date(2027, 2, 6));
    assert_eq!(say(TODAY, tet), "1 tháng 9 ngày");
    assert_eq!(remaining(TODAY, tet).total, 40);
    assert_eq!(date_text(tet), "Thứ Bảy 6/2/2027");
    assert_eq!(lunar_text(tet), "Mùng 1 tháng Giêng âm lịch");
}

#[test]
fn months_are_counted_before_days() {
    for (from, to, words) in [
        (date(2027, 1, 31), date(2027, 2, 28), "28 ngày"),
        (date(2027, 1, 31), date(2027, 3, 1), "1 tháng 1 ngày"),
        (date(2026, 12, 28), date(2027, 8, 28), "8 tháng"),
        (date(2026, 12, 28), date(2027, 12, 28), "1 năm"),
        (date(2026, 12, 28), date(2028, 1, 30), "1 năm 1 tháng 2 ngày"),
        (date(2027, 2, 5), date(2027, 2, 6), "1 ngày"),
        (date(2027, 2, 6), date(2027, 2, 6), "hôm nay"),
    ] {
        assert_eq!(say(from, to), words, "{from} to {to}");
    }
}

/// Years where a calendar worked out for China would be a day or a month off, among others.
#[test]
fn tet_follows_vietnam_time() {
    for (year, tet) in [
        (1968, date(1968, 1, 29)),
        (1985, date(1985, 1, 21)),
        (2007, date(2007, 2, 17)),
        (2025, date(2025, 1, 29)),
        (2026, date(2026, 2, 17)),
        (2028, date(2028, 1, 26)),
        (2030, date(2030, 2, 2)),
        (2053, date(2053, 2, 18)),
    ] {
        assert_eq!(from_lunar(1, 1, year), Some(tet));
    }
}

#[test]
fn leap_months() {
    let leap = |d: Date| to_lunar(d).map(|l| (l.day, l.month, l.leap));
    assert_eq!(leap(date(2025, 7, 25)), Some((1, 6, true)));
    assert_eq!(leap(date(1985, 3, 21)), Some((1, 2, true)));
    assert_eq!(leap(date(1985, 2, 20)), Some((1, 2, false)));
    assert_eq!(leap(date(2033, 12, 22)), Some((1, 11, true)));
}

#[test]
fn every_day_goes_to_lunar_and_back() {
    let mut day = date(1968, 1, 29);
    let mut before: Option<Lunar> = None;
    while day < date(2101, 1, 1) {
        let l = to_lunar(day).unwrap();
        if !l.leap {
            assert_eq!(from_lunar(l.day, l.month, l.year), Some(day));
        }
        if let Some(b) = before {
            assert!(l.day == b.day + 1 || (l.day == 1 && b.day >= 29), "{day}");
        }
        before = Some(l);
        day = day.tomorrow().unwrap();
    }
    assert_eq!(to_lunar(date(1960, 1, 1)), None);
}

#[test]
fn repeats() {
    let yearly = |c, d, m| next(&event(c, d, m, Repeat::Yearly), TODAY).unwrap();
    assert_eq!(yearly(Cal::Lunar, 10, 3), date(2027, 4, 16));
    assert_eq!(yearly(Cal::Lunar, 15, 8), date(2027, 9, 15));
    // Month 12 of lunar 2026 has 29 days, so the 30th is kept on the last day of the year.
    assert_eq!(yearly(Cal::Lunar, 30, 12), date(2027, 2, 5));
    assert_eq!(yearly(Cal::Solar, 29, 2), date(2027, 2, 28));
    assert_eq!(next(&event(Cal::Solar, 29, 2, Repeat::Yearly), date(2027, 3, 1)), Some(date(2028, 2, 29)));
    assert_eq!(yearly(Cal::Solar, 28, 12), TODAY);

    let full_moon = occurrences(&event(Cal::Lunar, 15, 1, Repeat::Monthly), date(2028, 5, 1), date(2028, 8, 31));
    // Lunar 2028 has a leap month 5, and it has a 15th too.
    assert_eq!(full_moon, [date(2028, 5, 9), date(2028, 6, 7), date(2028, 7, 7), date(2028, 8, 5)]);
    let end = occurrences(&event(Cal::Solar, 31, 1, Repeat::Monthly), date(2027, 1, 1), date(2027, 4, 30));
    assert_eq!(end, [date(2027, 1, 31), date(2027, 2, 28), date(2027, 3, 31), date(2027, 4, 30)]);
}

#[test]
fn an_event_that_happened_once_is_over() {
    let past = Event { year: Some(2026), ..event(Cal::Solar, 26, 12, Repeat::Once) };
    assert_eq!(next(&past, TODAY), None);
    assert_eq!(past.only_day(), Some(date(2026, 12, 26)));
}

#[test]
fn reminders_are_set_ahead_of_time() {
    let mut tet = event(Cal::Lunar, 1, 1, Repeat::Yearly);
    tet.name = "Tết".into();
    tet.remind = vec![30, 7, 1, 0];
    let now = date(2026, 12, 28).at(9, 0, 0, 0);
    let list = upcoming(std::slice::from_ref(&tet), time(8, 0, 0, 0), now);
    let seen: Vec<_> = list.iter().take(4).map(|r| (r.at.to_string(), r.title.as_str())).collect();
    assert_eq!(
        seen,
        [
            ("2027-01-07T08:00:00".into(), "Tết còn 30 ngày"),
            ("2027-01-30T08:00:00".into(), "Tết còn 7 ngày"),
            ("2027-02-05T08:00:00".into(), "Ngày mai là Tết"),
            ("2027-02-06T08:00:00".into(), "Hôm nay là Tết"),
        ]
    );
    assert_eq!(list[0].body, "Thứ Bảy 6/2/2027, mùng 1 tháng Giêng âm lịch");
    // Off from the evening of the 4th to the morning of the 6th: two were missed.
    let missed = between(&[tet], time(8, 0, 0, 0), date(2027, 2, 4).at(22, 0, 0, 0), date(2027, 2, 6).at(9, 0, 0, 0));
    assert_eq!(missed.len(), 2);
}

#[test]
fn no_more_reminders_than_macos_keeps() {
    let events: Vec<_> = (1..=28).map(|d| Event { id: d.to_string(), ..event(Cal::Solar, d, 1, Repeat::Monthly) }).collect();
    let list = upcoming(&events, time(8, 0, 0, 0), TODAY.at(9, 0, 0, 0));
    assert_eq!(list.len(), 50);
    assert!(list.is_sorted_by_key(|r| r.at));
}

#[test]
fn a_line_becomes_an_event() {
    let cases = [
        ("Giỗ bà nội 12/3 âm", "Giỗ bà nội", date(2027, 4, 18)),
        ("giỗ ông 30/12", "Giỗ ông", date(2027, 2, 5)),
        ("rằm hằng tháng", "Rằm", date(2027, 1, 22)),
        ("Cúng rằm hằng tháng", "Cúng rằm", date(2027, 1, 22)),
        ("Rằm tháng 7", "Rằm tháng 7", date(2027, 8, 16)),
        ("mùng 1 hằng tháng", "Mùng 1", date(2027, 1, 8)),
        ("Họp lớp 20/2/2027", "Họp lớp", date(2027, 2, 20)),
        ("Sinh nhật Dương 5/9", "Sinh nhật Dương", date(2027, 9, 5)),
        ("Nộp thuế 31/3", "Nộp thuế", date(2027, 3, 31)),
        ("Tái khám sau 10 ngày", "Tái khám", date(2027, 1, 7)),
        ("Tái khám 10 ngày nữa", "Tái khám", date(2027, 1, 7)),
        ("Đám cưới 8/2 âm lịch 2028", "Đám cưới", date(2028, 3, 3)),
        ("Tết Đoan Ngọ mùng 5 tháng 5 âm", "Tết Đoan Ngọ", date(2027, 6, 9)),
        ("Trả góp ngày 25 hằng tháng", "Trả góp", date(2027, 1, 25)),
        ("Giáng sinh 25/12 hằng năm", "Giáng sinh", date(2027, 12, 25)),
        ("Đóng học phí ngày mai", "Đóng học phí", date(2026, 12, 29)),
        ("đi chợ âm phủ 3/1", "Đi chợ âm phủ", date(2027, 1, 3)),
        ("Cúng ông Táo 23 tháng Chạp", "Cúng ông Táo", date(2027, 1, 30)),
        ("Giỗ cụ 5/11 al", "Giỗ cụ", date(2027, 12, 2)),
        ("Sinh nhật Âm 3/4 dương", "Sinh nhật Âm", date(2027, 4, 3)),
        ("Tết Dương lịch 1/1", "Tết Dương lịch", date(2027, 1, 1)),
        ("Họp 28/12", "Họp", TODAY),
    ];
    for (line, name, day) in cases {
        let event = parse(line, TODAY).unwrap_or_else(|| panic!("{line}: nothing read"));
        assert_eq!((event.name.as_str(), next(&event, TODAY)), (name, Some(day)), "{line}: {event:?}");
    }
    for line in ["Họp nhóm", "Thử 31/2", "Thử 5/13", "", "Tầng 3", "Phòng 12/3/20", "Mua 2 vé"] {
        assert_eq!(parse(line, TODAY), None, "{line}");
    }
    // Typed on a keyboard that sends marks apart from their letters.
    assert_eq!(parse("Gio\u{302}\u{303} ba\u{300} 12/3 a\u{302}m", TODAY).unwrap().calendar, Cal::Lunar);
}

#[test]
fn a_file_from_a_newer_version_keeps_its_fields() {
    let text = r##"{"id":"a","name":"Tết","calendar":"lunar","day":1,"month":1,"repeat":"yearly","remind":[1],"colour":"#f00"}"##;
    let event: Event = serde_json::from_str(text).unwrap();
    assert_eq!(event.repeat, Repeat::Yearly);
    assert!(serde_json::to_string(&event).unwrap().contains(r##""colour":"#f00""##));
}
