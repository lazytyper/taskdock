//! Datums- und Uhrzeit-Konverter für den Quick-Capture-Parser.

use chrono::{Datelike, Days, NaiveDate, NaiveTime};
use regex::Captures;

use super::Value;

fn num<T: std::str::FromStr>(c: &Captures<'_>, idx: usize) -> Option<T> {
    c.get(idx)?.as_str().parse().ok()
}

fn hm(hour: u32, minute: u32) -> Option<NaiveTime> {
    NaiveTime::from_hms_opt(hour, minute, 0)
}

pub(super) fn iso_date(c: &Captures<'_>, _: NaiveDate) -> Option<Value> {
    NaiveDate::from_ymd_opt(num(c, 2)?, num(c, 3)?, num(c, 4)?).map(Value::Date)
}

/// `DD.MM.` oder `DD.MM.YYYY`; ohne Jahr und bereits vergangen → nächstes Jahr.
pub(super) fn dmy_date(c: &Captures<'_>, today: NaiveDate) -> Option<Value> {
    let day: u32 = num(c, 2)?;
    let month: u32 = num(c, 3)?;
    if let Some(year) = num::<i32>(c, 4) {
        return NaiveDate::from_ymd_opt(year, month, day).map(Value::Date);
    }
    let this_year = NaiveDate::from_ymd_opt(today.year(), month, day);
    match this_year {
        Some(d) if d >= today => Some(Value::Date(d)),
        _ => NaiveDate::from_ymd_opt(today.year() + 1, month, day).map(Value::Date),
    }
}

/// `09:30-10:15`, `14-15:30 Uhr`, `von 9 bis 10 Uhr`. Reine Zahlenspannen ohne
/// Doppelpunkt und ohne „Uhr“ (z. B. `Kapitel 3-4`) gelten nicht als Zeitangabe.
pub(super) fn time_range(c: &Captures<'_>, _: NaiveDate) -> Option<Value> {
    let has_clock = c.get(3).is_some() || c.get(5).is_some() || c.get(6).is_some();
    if !has_clock {
        return None;
    }
    let start = hm(num(c, 2)?, num(c, 3).unwrap_or(0))?;
    let end = hm(num(c, 4)?, num(c, 5).unwrap_or(0))?;
    (end > start).then_some(Value::Range(start, end))
}

pub(super) fn clock_time(c: &Captures<'_>, _: NaiveDate) -> Option<Value> {
    hm(num(c, 2)?, num(c, 3)?).map(Value::Time)
}

pub(super) fn hour_time(c: &Captures<'_>, _: NaiveDate) -> Option<Value> {
    hm(num(c, 2)?, 0).map(Value::Time)
}

pub(super) fn relative_date(c: &Captures<'_>, today: NaiveDate) -> Option<Value> {
    let offset = match c[1].to_lowercase().as_str() {
        "heute" | "today" => 0,
        "morgen" | "tomorrow" => 1,
        "übermorgen" => 2,
        _ => return None,
    };
    today.checked_add_days(Days::new(offset)).map(Value::Date)
}
