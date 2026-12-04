//! Wiederholungs-Konverter des Quick-Capture-Parsers (`jeden Montag`, `täglich`, …).

use chrono::NaiveDateTime;
use regex::Captures;

use super::datetime_de_en::weekday_from_name;
use super::Value;
use crate::core::task_recurrence::{weekday_code, RecurrenceFrequency, RecurrenceSpec};

fn spec(frequency: RecurrenceFrequency, interval: u32) -> RecurrenceSpec {
    RecurrenceSpec {
        interval,
        ..RecurrenceSpec::simple(frequency)
    }
}

/// `jeden Montag`, `jeden 2. Montag` (alle 2 Wochen), `every friday`.
pub(super) fn every_weekday(c: &Captures<'_>, _: NaiveDateTime) -> Option<Value> {
    let day = weekday_from_name(c.name("day")?.as_str())?;
    let interval = c
        .name("nth")
        .and_then(|n| n.as_str().parse::<u32>().ok())
        .filter(|n| (1..=52).contains(n))
        .unwrap_or(1);
    Some(Value::Recurrence(RecurrenceSpec {
        frequency: RecurrenceFrequency::Weekly,
        interval,
        by_weekday: vec![weekday_code(day).to_string()],
        by_monthday: None,
    }))
}

/// `alle 3 Tage`, `every 2 weeks`.
pub(super) fn every_n_units(c: &Captures<'_>, _: NaiveDateTime) -> Option<Value> {
    let interval: u32 = c.name("n")?.as_str().parse().ok()?;
    if !(1..=999).contains(&interval) {
        return None;
    }
    let frequency = match c.name("unit")?.as_str().to_lowercase().as_str() {
        "stunden" | "stunde" | "std" | "hours" | "hour" | "h" => RecurrenceFrequency::Hourly,
        "tage" | "tagen" | "days" => RecurrenceFrequency::Daily,
        "wochen" | "weeks" => RecurrenceFrequency::Weekly,
        "monate" | "monaten" | "months" => RecurrenceFrequency::Monthly,
        "jahre" | "jahren" | "years" => RecurrenceFrequency::Yearly,
        _ => return None,
    };
    Some(Value::Recurrence(spec(frequency, interval)))
}

/// `täglich`, `werktags`, `wöchentlich`, `monatlich am 15.`, `jährlich`, `weekly` …
pub(super) fn keyword(c: &Captures<'_>, _: NaiveDateTime) -> Option<Value> {
    let word = c
        .name("word")?
        .as_str()
        .to_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let recurrence = match word.as_str() {
        "stündlich" | "hourly" | "jede stunde" | "every hour" => {
            spec(RecurrenceFrequency::Hourly, 1)
        }
        "täglich" | "daily" | "jeden tag" | "every day" => spec(RecurrenceFrequency::Daily, 1),
        "werktags" | "weekdays" | "jeden werktag" | "every weekday" => RecurrenceSpec {
            by_weekday: ["MO", "TU", "WE", "TH", "FR"].map(String::from).to_vec(),
            ..spec(RecurrenceFrequency::Weekly, 1)
        },
        "wöchentlich" | "weekly" | "jede woche" | "every week" => {
            spec(RecurrenceFrequency::Weekly, 1)
        }
        "monatlich" | "monthly" | "jeden monat" | "every month" => RecurrenceSpec {
            by_monthday: c
                .name("md")
                .and_then(|d| d.as_str().parse::<i32>().ok())
                .filter(|d| (1..=31).contains(d)),
            ..spec(RecurrenceFrequency::Monthly, 1)
        },
        "jährlich" | "yearly" | "annually" | "jedes jahr" | "every year" => {
            spec(RecurrenceFrequency::Yearly, 1)
        }
        _ => return None,
    };
    Some(Value::Recurrence(recurrence))
}
