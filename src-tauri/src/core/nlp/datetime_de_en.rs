//! Datums- und Uhrzeit-Konverter für den Quick-Capture-Parser (Deutsch/Englisch).

use chrono::{Datelike, Days, Duration, NaiveDate, NaiveDateTime, NaiveTime, Timelike, Weekday};
use regex::Captures;

use super::Value;

fn num<T: std::str::FromStr>(c: &Captures<'_>, idx: usize) -> Option<T> {
    c.get(idx)?.as_str().parse().ok()
}

fn hm(hour: u32, minute: u32) -> Option<NaiveTime> {
    NaiveTime::from_hms_opt(hour, minute, 0)
}

pub(super) fn iso_date(c: &Captures<'_>, _: NaiveDateTime) -> Option<Value> {
    NaiveDate::from_ymd_opt(num(c, 2)?, num(c, 3)?, num(c, 4)?).map(Value::Date)
}

/// `DD.MM.` oder `DD.MM.YYYY`; ohne Jahr und bereits vergangen → nächstes Jahr.
pub(super) fn dmy_date(c: &Captures<'_>, now: NaiveDateTime) -> Option<Value> {
    let today = now.date();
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
pub(super) fn time_range(c: &Captures<'_>, _: NaiveDateTime) -> Option<Value> {
    let has_clock = c.get(3).is_some() || c.get(5).is_some() || c.get(6).is_some();
    if !has_clock {
        return None;
    }
    let start = hm(num(c, 2)?, num(c, 3).unwrap_or(0))?;
    let end = hm(num(c, 4)?, num(c, 5).unwrap_or(0))?;
    (end > start).then_some(Value::Range(start, end))
}

pub(super) fn clock_time(c: &Captures<'_>, _: NaiveDateTime) -> Option<Value> {
    hm(num(c, 2)?, num(c, 3)?).map(Value::Time)
}

pub(super) fn hour_time(c: &Captures<'_>, _: NaiveDateTime) -> Option<Value> {
    hm(num(c, 2)?, 0).map(Value::Time)
}

pub(super) fn relative_date(c: &Captures<'_>, now: NaiveDateTime) -> Option<Value> {
    let offset = match c[1]
        .to_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .as_str()
    {
        "heute" | "today" => 0,
        "morgen" | "tomorrow" => 1,
        "übermorgen" | "day after tomorrow" => 2,
        _ => return None,
    };
    now.date()
        .checked_add_days(Days::new(offset))
        .map(Value::Date)
}

fn count_word(word: &str) -> Option<i64> {
    match word.to_lowercase().as_str() {
        "einer" | "einem" | "eine" | "ein" | "a" | "an" | "one" => Some(1),
        digits => digits.parse().ok(),
    }
}

fn add_months(date: NaiveDate, months: u32) -> Option<NaiveDate> {
    date.checked_add_months(chrono::Months::new(months))
}

/// `in 30 Minuten`, `in einer Stunde`, `in 2 Tagen`, `in 3 Wochen`, `in 1 Monat`.
pub(super) fn relative_offset(c: &Captures<'_>, now: NaiveDateTime) -> Option<Value> {
    let amount = count_word(c.name("n")?.as_str())?;
    if amount <= 0 {
        return None;
    }
    let unit = c.name("unit")?.as_str().to_lowercase();
    let minute_floor = now.with_second(0)?.with_nanosecond(0)?;
    match unit.as_str() {
        "minuten" | "minute" | "min" | "minutes" => {
            Some(Value::Instant(minute_floor + Duration::minutes(amount)))
        }
        "stunden" | "stunde" | "std" | "h" | "hours" | "hour" => {
            Some(Value::Instant(minute_floor + Duration::hours(amount)))
        }
        "tagen" | "tage" | "tag" | "d" | "days" | "day" => now
            .date()
            .checked_add_days(Days::new(u64::try_from(amount).ok()?))
            .map(Value::Date),
        "wochen" | "woche" | "weeks" | "week" => now
            .date()
            .checked_add_days(Days::new(u64::try_from(amount).ok()?.checked_mul(7)?))
            .map(Value::Date),
        "monaten" | "monat" | "months" | "month" => {
            add_months(now.date(), u32::try_from(amount).ok()?).map(Value::Date)
        }
        _ => None,
    }
}

pub(super) fn weekday_from_name(name: &str) -> Option<Weekday> {
    match name.to_lowercase().trim_end_matches('.') {
        "montag" | "monday" | "mo" | "mon" => Some(Weekday::Mon),
        "dienstag" | "tuesday" | "di" | "tue" => Some(Weekday::Tue),
        "mittwoch" | "wednesday" | "mi" | "wed" => Some(Weekday::Wed),
        "donnerstag" | "thursday" | "do" | "thu" => Some(Weekday::Thu),
        "freitag" | "friday" | "fr" | "fri" => Some(Weekday::Fri),
        "samstag" | "sonnabend" | "saturday" | "sa" | "sat" => Some(Weekday::Sat),
        "sonntag" | "sunday" | "so" | "sun" => Some(Weekday::Sun),
        _ => None,
    }
}

/// `Freitag`, `am Freitag`, `nächsten Freitag`, `next fri`. Ohne Zusatz zählt der
/// heutige Tag; „nächsten/next“ meint stets den nächsten Termin nach heute.
pub(super) fn weekday_date(c: &Captures<'_>, now: NaiveDateTime) -> Option<Value> {
    let day = weekday_from_name(c.name("day")?.as_str())?;
    let modifier = c.name("mod").map(|m| m.as_str().to_lowercase());
    let strict_next = matches!(
        modifier.as_deref(),
        Some("nächsten" | "nächste" | "nächster" | "next")
    );
    let today = now.date();
    let mut diff = (i64::from(day.num_days_from_monday())
        - i64::from(today.weekday().num_days_from_monday()))
    .rem_euclid(7);
    if strict_next && diff == 0 {
        diff = 7;
    }
    let date = today.checked_add_days(Days::new(u64::try_from(diff).ok()?))?;
    Some(Value::WeekdayDate {
        date,
        roll_if_past: !strict_next && diff == 0,
    })
}

/// `nächste Woche` / `next week` → Montag der kommenden Woche.
pub(super) fn next_week(_: &Captures<'_>, now: NaiveDateTime) -> Option<Value> {
    let today = now.date();
    let to_monday = 7 - u64::from(today.weekday().num_days_from_monday());
    today
        .checked_add_days(Days::new(to_monday))
        .map(Value::Date)
}
