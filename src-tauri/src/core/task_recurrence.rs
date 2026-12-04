//! Wiederholungsregeln für Aufgaben: Typen, RRULE-Text, Zeitzonen-Helfer und die
//! Berechnung des nächsten Fälligkeitstags beim Erledigen.

use chrono::{
    DateTime, Datelike, Days, LocalResult, NaiveDate, NaiveDateTime, NaiveTime, TimeZone, Utc,
    Weekday,
};
use chrono_tz::Tz;
use serde::{Deserialize, Serialize};
use specta::Type;

use crate::error::{CoreError, CoreResult};

pub const DEFAULT_TIMEZONE: &str = "Europe/Berlin";
const WEEKDAY_CODES: [&str; 7] = ["MO", "TU", "WE", "TH", "FR", "SA", "SU"];
const MAX_SEARCH_ITERATIONS: u32 = 2000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum RecurrenceFrequency {
    Hourly,
    Daily,
    Weekly,
    Monthly,
    Yearly,
}

impl RecurrenceFrequency {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Hourly => "hourly",
            Self::Daily => "daily",
            Self::Weekly => "weekly",
            Self::Monthly => "monthly",
            Self::Yearly => "yearly",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "hourly" => Some(Self::Hourly),
            "daily" => Some(Self::Daily),
            "weekly" => Some(Self::Weekly),
            "monthly" => Some(Self::Monthly),
            "yearly" => Some(Self::Yearly),
            _ => None,
        }
    }

    fn rrule_name(self) -> &'static str {
        match self {
            Self::Hourly => "HOURLY",
            Self::Daily => "DAILY",
            Self::Weekly => "WEEKLY",
            Self::Monthly => "MONTHLY",
            Self::Yearly => "YEARLY",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum AnchorMode {
    /// Nächster Termin ab dem alten Fälligkeitsdatum.
    #[default]
    Schedule,
    /// Nächster Termin ab dem Erledigungszeitpunkt.
    Completion,
}

impl AnchorMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Schedule => "schedule",
            Self::Completion => "completion",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "schedule" => Some(Self::Schedule),
            "completion" => Some(Self::Completion),
            _ => None,
        }
    }
}

/// Kern einer Wiederholung (ohne Serienende und Zeitzone); wird vom Parser und
/// von den Eingabe-DTOs gemeinsam genutzt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct RecurrenceSpec {
    pub frequency: RecurrenceFrequency,
    pub interval: u32,
    /// Wochentage als `MO`…`SU` (nur sinnvoll für `weekly`).
    pub by_weekday: Vec<String>,
    /// Tag im Monat (1…31) oder -1 für den letzten Tag (nur `monthly`).
    pub by_monthday: Option<i32>,
}

impl RecurrenceSpec {
    pub fn simple(frequency: RecurrenceFrequency) -> Self {
        Self {
            frequency,
            interval: 1,
            by_weekday: Vec::new(),
            by_monthday: None,
        }
    }

    pub fn validate(&self) -> CoreResult<()> {
        if self.interval == 0 || self.interval > 999 {
            return Err(CoreError::validation(
                "recurrence.interval",
                "Intervall muss zwischen 1 und 999 liegen",
            ));
        }
        for code in &self.by_weekday {
            if weekday_from_code(code).is_none() {
                return Err(CoreError::validation(
                    "recurrence.by_weekday",
                    format!("Unbekannter Wochentag: {code}"),
                ));
            }
        }
        if let Some(day) = self.by_monthday {
            if day == 0 || !(-31..=31).contains(&day) {
                return Err(CoreError::validation(
                    "recurrence.by_monthday",
                    "Monatstag muss 1…31 oder negativ (vom Ende) sein",
                ));
            }
        }
        Ok(())
    }

    /// Kanonischer RFC-5545-Ausdruck, z. B. `FREQ=WEEKLY;INTERVAL=1;BYDAY=MO,FR`.
    pub fn rrule_text(&self) -> String {
        let mut text = format!(
            "FREQ={};INTERVAL={}",
            self.frequency.rrule_name(),
            self.interval
        );
        if !self.by_weekday.is_empty() {
            text.push_str(";BYDAY=");
            text.push_str(&self.by_weekday.join(","));
        }
        if let Some(day) = self.by_monthday {
            text.push_str(&format!(";BYMONTHDAY={day}"));
        }
        text
    }

    fn weekday_set(&self) -> Vec<Weekday> {
        self.by_weekday
            .iter()
            .filter_map(|c| weekday_from_code(c))
            .collect()
    }
}

pub fn weekday_code(day: Weekday) -> &'static str {
    WEEKDAY_CODES[day.num_days_from_monday() as usize]
}

pub fn weekday_from_code(code: &str) -> Option<Weekday> {
    WEEKDAY_CODES
        .iter()
        .position(|c| c.eq_ignore_ascii_case(code))
        .and_then(|i| u8::try_from(i).ok())
        .and_then(|i| Weekday::try_from(i).ok())
}

pub fn parse_timezone(name: &str) -> CoreResult<Tz> {
    name.parse::<Tz>()
        .map_err(|_| CoreError::validation("timezone", format!("Unbekannte Zeitzone: {name}")))
}

/// Lokale Wanduhrzeit → UTC. Nicht existierende Zeiten (Sommerzeit-Lücke) werden um
/// eine Stunde nach vorn geschoben, mehrdeutige (Herbst) nehmen den früheren Zeitpunkt.
pub fn local_to_utc(tz: Tz, local: NaiveDateTime) -> DateTime<Utc> {
    match tz.from_local_datetime(&local) {
        LocalResult::Single(dt) => dt.with_timezone(&Utc),
        LocalResult::Ambiguous(first, _) => first.with_timezone(&Utc),
        LocalResult::None => tz
            .from_local_datetime(&(local + chrono::Duration::hours(1)))
            .earliest()
            .map(|dt| dt.with_timezone(&Utc))
            .unwrap_or_else(|| Utc.from_utc_datetime(&local)),
    }
}

pub fn utc_to_local(tz: Tz, instant: DateTime<Utc>) -> NaiveDateTime {
    instant.with_timezone(&tz).naive_local()
}

pub fn parse_utc(field: &str, value: &str) -> CoreResult<DateTime<Utc>> {
    if !value.ends_with('Z') {
        return Err(CoreError::validation(field, "Erwartet ISO-8601 UTC (…Z)"));
    }
    DateTime::parse_from_rfc3339(value)
        .map(|d| d.with_timezone(&Utc))
        .map_err(|_| CoreError::validation(field, "Erwartet ISO-8601 UTC (…Z)"))
}

pub fn format_utc(instant: DateTime<Utc>) -> String {
    instant.format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string()
}

pub fn parse_day(field: &str, value: &str) -> CoreResult<NaiveDate> {
    NaiveDate::parse_from_str(value, "%Y-%m-%d")
        .map_err(|_| CoreError::validation(field, "Erwartet YYYY-MM-DD"))
}

pub fn parse_hm(field: &str, value: &str) -> CoreResult<NaiveTime> {
    NaiveTime::parse_from_str(value, "%H:%M")
        .map_err(|_| CoreError::validation(field, "Erwartet HH:MM"))
}

fn days_in_month(year: i32, month: u32) -> u32 {
    let next = if month == 12 {
        NaiveDate::from_ymd_opt(year + 1, 1, 1)
    } else {
        NaiveDate::from_ymd_opt(year, month + 1, 1)
    };
    next.and_then(|d| d.pred_opt()).map_or(28, |d| d.day())
}

/// Setzt einen Monatstag; zu große Tage (`31.` im April) werden auf das Monatsende
/// gekürzt, negative zählen vom Monatsende (`-1` = letzter Tag).
fn clamp_day(year: i32, month: u32, day: i32) -> Option<NaiveDate> {
    let last = days_in_month(year, month);
    let resolved = if day < 0 {
        let from_end = u32::try_from(-day).ok()?;
        last.checked_sub(from_end - 1)
            .filter(|d| *d >= 1)
            .unwrap_or(1)
    } else {
        u32::try_from(day).ok()?.min(last)
    };
    NaiveDate::from_ymd_opt(year, month, resolved)
}

fn add_months(year: i32, month: u32, delta: u32) -> (i32, u32) {
    let total = i64::from(year) * 12 + i64::from(month - 1) + i64::from(delta);
    let y = i32::try_from(total.div_euclid(12)).unwrap_or(year);
    let m = u32::try_from(total.rem_euclid(12)).unwrap_or(0) + 1;
    (y, m)
}

fn monday_of(date: NaiveDate) -> NaiveDate {
    date - Days::new(u64::from(date.weekday().num_days_from_monday()))
}

/// Erster Termin der Regel am oder nach `from` (für die Vorbelegung des Datums
/// einer neu angelegten Serie, z. B. „jeden Montag“).
pub fn first_on_or_after(spec: &RecurrenceSpec, from: NaiveDate) -> NaiveDate {
    match spec.frequency {
        RecurrenceFrequency::Weekly => {
            let set = spec.weekday_set();
            if set.is_empty() {
                return from;
            }
            (0..7)
                .filter_map(|i| from.checked_add_days(Days::new(i)))
                .find(|d| set.contains(&d.weekday()))
                .unwrap_or(from)
        }
        RecurrenceFrequency::Monthly => match spec.by_monthday {
            Some(day) => {
                let this_month = clamp_day(from.year(), from.month(), day).filter(|d| *d >= from);
                this_month.unwrap_or_else(|| {
                    let (y, m) = add_months(from.year(), from.month(), 1);
                    clamp_day(y, m, day).unwrap_or(from)
                })
            }
            None => from,
        },
        _ => from,
    }
}

/// Nächster Termin strikt nach `anchor` (kalendertagsbasiert; stündlich → nächster Tag
/// nur als Fallback, wenn keine Uhrzeit vorliegt).
pub fn next_after(spec: &RecurrenceSpec, anchor: NaiveDate) -> Option<NaiveDate> {
    let interval = spec.interval.max(1);
    match spec.frequency {
        RecurrenceFrequency::Hourly => {
            // Ohne Uhrzeit: mindestens ein Kalendertag weiter, damit All-Day-Serien
            // nicht auf demselben Tag kleben bleiben.
            let hours = u64::from(interval);
            let days = (hours.saturating_add(23)) / 24;
            anchor.checked_add_days(Days::new(days.max(1)))
        }
        RecurrenceFrequency::Daily => anchor.checked_add_days(Days::new(u64::from(interval))),
        RecurrenceFrequency::Weekly => {
            let set = spec.weekday_set();
            if set.is_empty() {
                return anchor.checked_add_days(Days::new(7 * u64::from(interval)));
            }
            let anchor_week = monday_of(anchor);
            (1..=(7 * u64::from(interval) + 7))
                .filter_map(|i| anchor.checked_add_days(Days::new(i)))
                .find(|d| {
                    let weeks = (monday_of(*d) - anchor_week).num_days() / 7;
                    set.contains(&d.weekday()) && weeks % i64::from(interval) == 0
                })
        }
        RecurrenceFrequency::Monthly => {
            let day = spec.by_monthday.unwrap_or_else(|| anchor.day() as i32);
            if interval == 1 && spec.by_monthday.is_some() {
                if let Some(same_month) = clamp_day(anchor.year(), anchor.month(), day) {
                    if same_month > anchor {
                        return Some(same_month);
                    }
                }
            }
            let (y, m) = add_months(anchor.year(), anchor.month(), interval);
            clamp_day(y, m, day)
        }
        RecurrenceFrequency::Yearly => {
            let year = anchor.year().checked_add(i32::try_from(interval).ok()?)?;
            clamp_day(year, anchor.month(), anchor.day() as i32)
        }
    }
}

/// Nächster Zeitpunkt strikt nach `anchor` (Wandzeit). Für stündliche Regeln die
/// kanonische Fortschaltung; sonst Tagessprung bei gleicher Uhrzeit.
pub fn next_after_datetime(
    spec: &RecurrenceSpec,
    anchor: NaiveDateTime,
) -> Option<NaiveDateTime> {
    let interval = spec.interval.max(1);
    match spec.frequency {
        RecurrenceFrequency::Hourly => {
            Some(anchor + chrono::Duration::hours(i64::from(interval)))
        }
        _ => {
            let next_day = next_after(spec, anchor.date())?;
            Some(next_day.and_time(anchor.time()))
        }
    }
}

/// Nächster Termin nach `base`, der zusätzlich nach `not_before` liegt (damit
/// überfällige Serien nicht in der Vergangenheit weiterlaufen).
pub fn next_occurrence(
    spec: &RecurrenceSpec,
    base: NaiveDate,
    not_before: NaiveDate,
) -> Option<NaiveDate> {
    let mut current = next_after(spec, base)?;
    for _ in 0..MAX_SEARCH_ITERATIONS {
        if current > not_before {
            return Some(current);
        }
        current = next_after(spec, current)?;
    }
    None
}

/// Wie [`next_occurrence`], aber mit Wandzeit (für stündliche Rollover).
pub fn next_occurrence_datetime(
    spec: &RecurrenceSpec,
    base: NaiveDateTime,
    not_before: NaiveDateTime,
) -> Option<NaiveDateTime> {
    let mut current = next_after_datetime(spec, base)?;
    for _ in 0..MAX_SEARCH_ITERATIONS {
        if current > not_before {
            return Some(current);
        }
        current = next_after_datetime(spec, current)?;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }

    fn weekly(days: &[&str], interval: u32) -> RecurrenceSpec {
        RecurrenceSpec {
            frequency: RecurrenceFrequency::Weekly,
            interval,
            by_weekday: days.iter().map(|s| (*s).to_string()).collect(),
            by_monthday: None,
        }
    }

    #[test]
    fn rrule_text_is_canonical() {
        assert_eq!(
            weekly(&["MO", "FR"], 1).rrule_text(),
            "FREQ=WEEKLY;INTERVAL=1;BYDAY=MO,FR"
        );
        let monthly = RecurrenceSpec {
            frequency: RecurrenceFrequency::Monthly,
            interval: 2,
            by_weekday: vec![],
            by_monthday: Some(-1),
        };
        assert_eq!(
            monthly.rrule_text(),
            "FREQ=MONTHLY;INTERVAL=2;BYMONTHDAY=-1"
        );
    }

    #[test]
    fn daily_and_simple_weekly() {
        let daily = RecurrenceSpec::simple(RecurrenceFrequency::Daily);
        assert_eq!(next_after(&daily, d(2026, 12, 31)), Some(d(2027, 1, 1)));
        let weekly = RecurrenceSpec::simple(RecurrenceFrequency::Weekly);
        assert_eq!(next_after(&weekly, d(2026, 12, 1)), Some(d(2026, 12, 8)));
    }

    #[test]
    fn hourly_advances_by_interval_hours() {
        let hourly = RecurrenceSpec::simple(RecurrenceFrequency::Hourly);
        let base = d(2026, 12, 1).and_hms_opt(9, 15, 0).unwrap();
        assert_eq!(
            next_after_datetime(&hourly, base),
            Some(d(2026, 12, 1).and_hms_opt(10, 15, 0).unwrap())
        );
        let every_3 = RecurrenceSpec {
            frequency: RecurrenceFrequency::Hourly,
            interval: 3,
            by_weekday: vec![],
            by_monthday: None,
        };
        assert_eq!(
            next_after_datetime(&every_3, base),
            Some(d(2026, 12, 1).and_hms_opt(12, 15, 0).unwrap())
        );
        // Über Mitternacht.
        let late = d(2026, 12, 1).and_hms_opt(23, 0, 0).unwrap();
        assert_eq!(
            next_after_datetime(&hourly, late),
            Some(d(2026, 12, 2).and_hms_opt(0, 0, 0).unwrap())
        );
        assert_eq!(hourly.rrule_text(), "FREQ=HOURLY;INTERVAL=1");
        assert_eq!(
            next_occurrence_datetime(
                &hourly,
                d(2026, 12, 1).and_hms_opt(8, 0, 0).unwrap(),
                d(2026, 12, 1).and_hms_opt(10, 30, 0).unwrap(),
            ),
            Some(d(2026, 12, 1).and_hms_opt(11, 0, 0).unwrap())
        );
    }

    #[test]
    fn weekly_with_weekdays_and_interval() {
        let spec = weekly(&["MO", "WE", "FR"], 1);
        assert_eq!(next_after(&spec, d(2026, 12, 4)), Some(d(2026, 12, 7)));
        assert_eq!(next_after(&spec, d(2026, 12, 7)), Some(d(2026, 12, 9)));
        // Alle 2 Wochen montags: Montag 2026-12-07 → 2026-12-21.
        let biweekly = weekly(&["MO"], 2);
        assert_eq!(next_after(&biweekly, d(2026, 12, 7)), Some(d(2026, 12, 21)));
    }

    #[test]
    fn monthly_clamps_to_month_end() {
        let spec = RecurrenceSpec {
            frequency: RecurrenceFrequency::Monthly,
            interval: 1,
            by_weekday: vec![],
            by_monthday: Some(31),
        };
        assert_eq!(next_after(&spec, d(2027, 3, 31)), Some(d(2027, 4, 30)));
        assert_eq!(next_after(&spec, d(2027, 1, 31)), Some(d(2027, 2, 28)));
        assert_eq!(next_after(&spec, d(2027, 4, 30)), Some(d(2027, 5, 31)));
        let last = RecurrenceSpec {
            by_monthday: Some(-1),
            ..spec
        };
        assert_eq!(next_after(&last, d(2028, 1, 31)), Some(d(2028, 2, 29)));
    }

    #[test]
    fn monthly_without_day_uses_anchor_day() {
        let spec = RecurrenceSpec::simple(RecurrenceFrequency::Monthly);
        assert_eq!(next_after(&spec, d(2026, 12, 15)), Some(d(2027, 1, 15)));
    }

    #[test]
    fn yearly_handles_leap_day() {
        let spec = RecurrenceSpec::simple(RecurrenceFrequency::Yearly);
        assert_eq!(next_after(&spec, d(2028, 2, 29)), Some(d(2029, 2, 28)));
        assert_eq!(next_after(&spec, d(2026, 12, 1)), Some(d(2027, 12, 1)));
    }

    #[test]
    fn next_occurrence_skips_past_dates() {
        let daily = RecurrenceSpec::simple(RecurrenceFrequency::Daily);
        assert_eq!(
            next_occurrence(&daily, d(2026, 11, 20), d(2026, 12, 1)),
            Some(d(2026, 12, 2))
        );
        assert_eq!(
            next_occurrence(&daily, d(2026, 12, 5), d(2026, 12, 1)),
            Some(d(2026, 12, 6))
        );
    }

    #[test]
    fn first_on_or_after_for_weekday_and_monthday() {
        // 2026-12-01 ist ein Dienstag.
        assert_eq!(
            first_on_or_after(&weekly(&["MO"], 1), d(2026, 12, 1)),
            d(2026, 12, 7)
        );
        assert_eq!(
            first_on_or_after(&weekly(&["TU"], 1), d(2026, 12, 1)),
            d(2026, 12, 1)
        );
        let monthly = RecurrenceSpec {
            frequency: RecurrenceFrequency::Monthly,
            interval: 1,
            by_weekday: vec![],
            by_monthday: Some(5),
        };
        assert_eq!(first_on_or_after(&monthly, d(2026, 12, 1)), d(2026, 12, 5));
        assert_eq!(first_on_or_after(&monthly, d(2026, 12, 6)), d(2027, 1, 5));
    }

    #[test]
    fn local_time_survives_dst_change() {
        let tz = parse_timezone("Europe/Berlin").unwrap();
        let winter = local_to_utc(tz, d(2027, 3, 26).and_hms_opt(9, 0, 0).unwrap());
        let summer = local_to_utc(tz, d(2027, 3, 29).and_hms_opt(9, 0, 0).unwrap());
        assert_eq!(format_utc(winter), "2027-03-26T08:00:00.000Z");
        assert_eq!(format_utc(summer), "2027-03-29T07:00:00.000Z");
        // 02:30 existiert am 28.03.2027 nicht und wird nach vorn geschoben.
        let gap = local_to_utc(tz, d(2027, 3, 28).and_hms_opt(2, 30, 0).unwrap());
        assert_eq!(format_utc(gap), "2027-03-28T01:30:00.000Z");
    }

    #[test]
    fn validation_rejects_bad_specs() {
        let mut spec = RecurrenceSpec::simple(RecurrenceFrequency::Weekly);
        assert!(spec.validate().is_ok());
        spec.interval = 0;
        assert!(spec.validate().is_err());
        spec.interval = 1;
        spec.by_weekday = vec!["XX".into()];
        assert!(spec.validate().is_err());
        spec.by_weekday.clear();
        spec.by_monthday = Some(0);
        assert!(spec.validate().is_err());
    }
}
