//! Wiederholungsregeln (RFC 5545 `RRULE`) und Serien-Expansion.
//!
//! Die Expansion rechnet in **lokaler Wandzeit** der IANA-Zeitzone des Termins und
//! löst jede Instanz erst danach nach UTC auf. Ein Termin um 09:00 Europe/Berlin
//! bleibt dadurch über Sommer-/Winterzeitumstellungen hinweg um 09:00 Ortszeit.
//!
//! Unterstützt: `FREQ` (HOURLY/DAILY/WEEKLY/MONTHLY/YEARLY), `INTERVAL`, `COUNT`, `UNTIL`,
//! `BYDAY` (inkl. Ordinalen wie `1MO`/`-1FR` bei MONTHLY/YEARLY), `BYMONTHDAY`,
//! `BYMONTH`, `WKST`. Alles andere wird mit `CoreError::Validation` abgelehnt.

use std::collections::VecDeque;
use std::fmt::Write as _;

use chrono::{
    DateTime, Datelike, Duration, LocalResult, NaiveDate, NaiveDateTime, NaiveTime, Offset,
    TimeZone, Utc, Weekday,
};
use chrono_tz::Tz;

use crate::error::{CoreError, CoreResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Freq {
    Hourly,
    Daily,
    Weekly,
    Monthly,
    Yearly,
}

impl Freq {
    pub fn as_rrule(self) -> &'static str {
        match self {
            Self::Hourly => "HOURLY",
            Self::Daily => "DAILY",
            Self::Weekly => "WEEKLY",
            Self::Monthly => "MONTHLY",
            Self::Yearly => "YEARLY",
        }
    }

    pub fn as_column(self) -> &'static str {
        match self {
            Self::Hourly => "hourly",
            Self::Daily => "daily",
            Self::Weekly => "weekly",
            Self::Monthly => "monthly",
            Self::Yearly => "yearly",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ByDay {
    /// `1` = erster, `-1` = letzter … (nur MONTHLY/YEARLY).
    pub ordinal: Option<i32>,
    pub weekday: Weekday,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Until {
    Date(NaiveDate),
    Instant(DateTime<Utc>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RRule {
    pub freq: Freq,
    pub interval: u32,
    pub by_day: Vec<ByDay>,
    pub by_monthday: Vec<i32>,
    pub by_month: Vec<u32>,
    pub count: Option<u32>,
    pub until: Option<Until>,
    pub wkst: Weekday,
}

fn weekday_code(w: Weekday) -> &'static str {
    match w {
        Weekday::Mon => "MO",
        Weekday::Tue => "TU",
        Weekday::Wed => "WE",
        Weekday::Thu => "TH",
        Weekday::Fri => "FR",
        Weekday::Sat => "SA",
        Weekday::Sun => "SU",
    }
}

pub fn parse_weekday(code: &str) -> Option<Weekday> {
    match code {
        "MO" => Some(Weekday::Mon),
        "TU" => Some(Weekday::Tue),
        "WE" => Some(Weekday::Wed),
        "TH" => Some(Weekday::Thu),
        "FR" => Some(Weekday::Fri),
        "SA" => Some(Weekday::Sat),
        "SU" => Some(Weekday::Sun),
        _ => None,
    }
}

fn invalid(message: impl Into<String>) -> CoreError {
    CoreError::validation("recurrence_rrule", message)
}

fn parse_until(value: &str) -> CoreResult<Until> {
    if let Ok(d) = NaiveDate::parse_from_str(value, "%Y%m%d") {
        return Ok(Until::Date(d));
    }
    let trimmed = value.trim_end_matches('Z');
    NaiveDateTime::parse_from_str(trimmed, "%Y%m%dT%H%M%S")
        .map(|dt| Until::Instant(Utc.from_utc_datetime(&dt)))
        .map_err(|_| invalid(format!("Ungültiges UNTIL: {value}")))
}

impl RRule {
    pub fn parse(text: &str) -> CoreResult<Self> {
        let body = text.trim();
        let body = body
            .strip_prefix("RRULE:")
            .or_else(|| body.strip_prefix("rrule:"))
            .unwrap_or(body);
        let mut rule = Self {
            freq: Freq::Daily,
            interval: 1,
            by_day: Vec::new(),
            by_monthday: Vec::new(),
            by_month: Vec::new(),
            count: None,
            until: None,
            wkst: Weekday::Mon,
        };
        let mut freq = None;
        for part in body.split(';').filter(|p| !p.trim().is_empty()) {
            let (key, value) = part
                .split_once('=')
                .ok_or_else(|| invalid(format!("Ungültiger Regelteil: {part}")))?;
            let value = value.trim();
            match key.trim().to_ascii_uppercase().as_str() {
                "FREQ" => {
                    freq = Some(match value.to_ascii_uppercase().as_str() {
                        "HOURLY" => Freq::Hourly,
                        "DAILY" => Freq::Daily,
                        "WEEKLY" => Freq::Weekly,
                        "MONTHLY" => Freq::Monthly,
                        "YEARLY" => Freq::Yearly,
                        other => {
                            return Err(invalid(format!("FREQ={other} wird nicht unterstützt")))
                        }
                    });
                }
                "INTERVAL" => {
                    rule.interval = value
                        .parse::<u32>()
                        .ok()
                        .filter(|n| (1..=1000).contains(n))
                        .ok_or_else(|| invalid("INTERVAL muss zwischen 1 und 1000 liegen"))?;
                }
                "COUNT" => {
                    rule.count = Some(
                        value
                            .parse::<u32>()
                            .ok()
                            .filter(|n| *n >= 1)
                            .ok_or_else(|| invalid("COUNT muss ≥ 1 sein"))?,
                    );
                }
                "UNTIL" => rule.until = Some(parse_until(value)?),
                "BYDAY" => {
                    for item in value.split(',') {
                        let item = item.trim().to_ascii_uppercase();
                        if item.len() < 2 {
                            return Err(invalid(format!("Ungültiges BYDAY: {item}")));
                        }
                        let (num, code) = item.split_at(item.len() - 2);
                        let weekday = parse_weekday(code)
                            .ok_or_else(|| invalid(format!("Ungültiges BYDAY: {item}")))?;
                        let ordinal = if num.is_empty() {
                            None
                        } else {
                            let n = num
                                .parse::<i32>()
                                .map_err(|_| invalid(format!("Ungültiges BYDAY: {item}")))?;
                            if n == 0 || n.abs() > 5 {
                                return Err(invalid(format!("Ungültiges BYDAY: {item}")));
                            }
                            Some(n)
                        };
                        rule.by_day.push(ByDay { ordinal, weekday });
                    }
                }
                "BYMONTHDAY" => {
                    for item in value.split(',') {
                        let n = item
                            .trim()
                            .parse::<i32>()
                            .ok()
                            .filter(|n| *n != 0 && n.abs() <= 31)
                            .ok_or_else(|| invalid(format!("Ungültiges BYMONTHDAY: {item}")))?;
                        rule.by_monthday.push(n);
                    }
                }
                "BYMONTH" => {
                    for item in value.split(',') {
                        let n = item
                            .trim()
                            .parse::<u32>()
                            .ok()
                            .filter(|n| (1..=12).contains(n))
                            .ok_or_else(|| invalid(format!("Ungültiges BYMONTH: {item}")))?;
                        rule.by_month.push(n);
                    }
                }
                "WKST" => {
                    rule.wkst = parse_weekday(&value.to_ascii_uppercase())
                        .ok_or_else(|| invalid(format!("Ungültiges WKST: {value}")))?;
                }
                other => {
                    return Err(invalid(format!("{other} wird nicht unterstützt")));
                }
            }
        }
        rule.freq = freq.ok_or_else(|| invalid("FREQ fehlt"))?;
        if rule.count.is_some() && rule.until.is_some() {
            return Err(invalid("COUNT und UNTIL schließen sich aus"));
        }
        if rule.freq == Freq::Hourly
            && (!rule.by_day.is_empty()
                || !rule.by_monthday.is_empty()
                || !rule.by_month.is_empty())
        {
            return Err(invalid(
                "BYDAY/BYMONTHDAY/BYMONTH werden bei HOURLY nicht unterstützt",
            ));
        }
        if matches!(rule.freq, Freq::Daily | Freq::Weekly | Freq::Hourly)
            && rule.by_day.iter().any(|d| d.ordinal.is_some())
        {
            return Err(invalid("Ordinale BYDAY-Werte nur bei MONTHLY/YEARLY"));
        }
        if rule.freq == Freq::Yearly
            && rule.by_month.is_empty()
            && rule.by_day.iter().any(|d| d.ordinal.is_some())
        {
            return Err(invalid("Ordinale BYDAY-Werte bei YEARLY erfordern BYMONTH"));
        }
        rule.by_day
            .sort_by_key(|d| (d.ordinal, d.weekday.num_days_from_monday()));
        rule.by_day.dedup();
        rule.by_monthday.sort_unstable();
        rule.by_monthday.dedup();
        rule.by_month.sort_unstable();
        rule.by_month.dedup();
        Ok(rule)
    }

    /// Kanonische Textform (stabil für Speicherung und Vergleiche).
    pub fn to_text(&self) -> String {
        let mut out = format!("FREQ={}", self.freq.as_rrule());
        if self.interval != 1 {
            let _ = write!(out, ";INTERVAL={}", self.interval);
        }
        if !self.by_month.is_empty() {
            let list: Vec<String> = self.by_month.iter().map(u32::to_string).collect();
            let _ = write!(out, ";BYMONTH={}", list.join(","));
        }
        if !self.by_monthday.is_empty() {
            let list: Vec<String> = self.by_monthday.iter().map(i32::to_string).collect();
            let _ = write!(out, ";BYMONTHDAY={}", list.join(","));
        }
        if !self.by_day.is_empty() {
            let list: Vec<String> = self
                .by_day
                .iter()
                .map(|d| {
                    format!(
                        "{}{}",
                        d.ordinal.map(|n| n.to_string()).unwrap_or_default(),
                        weekday_code(d.weekday)
                    )
                })
                .collect();
            let _ = write!(out, ";BYDAY={}", list.join(","));
        }
        if self.wkst != Weekday::Mon {
            let _ = write!(out, ";WKST={}", weekday_code(self.wkst));
        }
        if let Some(count) = self.count {
            let _ = write!(out, ";COUNT={count}");
        }
        match self.until {
            Some(Until::Date(d)) => {
                let _ = write!(out, ";UNTIL={}", d.format("%Y%m%d"));
            }
            Some(Until::Instant(i)) => {
                let _ = write!(out, ";UNTIL={}", i.format("%Y%m%dT%H%M%SZ"));
            }
            None => {}
        }
        out
    }

    pub fn until_iso(&self) -> Option<String> {
        match self.until? {
            // Rand von einem Tag, damit lokale Zeitzonen-Versätze den Treffer nicht verfehlen.
            Until::Date(d) => Some(format!(
                "{}T23:59:59.000Z",
                (d + Duration::days(1)).format("%Y-%m-%d")
            )),
            Until::Instant(i) => Some(i.format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string()),
        }
    }
}

// ---------------------------------------------------------------------------
// Datums-Hilfen
// ---------------------------------------------------------------------------

fn days_in_month(year: i32, month: u32) -> u32 {
    let (ny, nm) = if month == 12 {
        (year + 1, 1)
    } else {
        (year, month + 1)
    };
    NaiveDate::from_ymd_opt(ny, nm, 1)
        .and_then(|d| d.pred_opt())
        .map_or(28, |d| d.day())
}

fn month_add(year: i32, month: u32, delta: i64) -> (i32, u32) {
    let total = i64::from(year) * 12 + i64::from(month) - 1 + delta;
    (
        i32::try_from(total.div_euclid(12)).unwrap_or(year),
        u32::try_from(total.rem_euclid(12)).unwrap_or(0) + 1,
    )
}

/// Alle Tage eines Monats, die `by_monthday`/`by_day` (falls gesetzt) erfüllen;
/// ohne Angaben der Tag von `fallback_day` (ungültige Tage entfallen laut RFC).
fn month_days(
    year: i32,
    month: u32,
    by_monthday: &[i32],
    by_day: &[ByDay],
    fallback_day: u32,
) -> Vec<NaiveDate> {
    let dim = days_in_month(year, month);
    let mut days: Vec<u32> = Vec::new();
    if !by_monthday.is_empty() {
        for n in by_monthday {
            let day = if *n > 0 {
                u32::try_from(*n).unwrap_or(0)
            } else {
                let from_end = u32::try_from(-*n).unwrap_or(0);
                if from_end > dim {
                    0
                } else {
                    dim + 1 - from_end
                }
            };
            if (1..=dim).contains(&day) {
                days.push(day);
            }
        }
        if !by_day.is_empty() {
            days.retain(|d| {
                NaiveDate::from_ymd_opt(year, month, *d)
                    .is_some_and(|date| by_day.iter().any(|b| b.weekday == date.weekday()))
            });
        }
    } else if !by_day.is_empty() {
        for b in by_day {
            let matching: Vec<u32> = (1..=dim)
                .filter(|d| {
                    NaiveDate::from_ymd_opt(year, month, *d)
                        .is_some_and(|x| x.weekday() == b.weekday)
                })
                .collect();
            match b.ordinal {
                None => days.extend(matching),
                Some(n) if n > 0 => {
                    if let Some(d) = matching.get(usize::try_from(n - 1).unwrap_or(usize::MAX)) {
                        days.push(*d);
                    }
                }
                Some(n) => {
                    let idx = matching.len() as i64 + i64::from(n);
                    if idx >= 0 {
                        if let Some(d) = matching.get(usize::try_from(idx).unwrap_or(usize::MAX)) {
                            days.push(*d);
                        }
                    }
                }
            }
        }
    } else if fallback_day <= dim {
        days.push(fallback_day);
    }
    days.sort_unstable();
    days.dedup();
    days.into_iter()
        .filter_map(|d| NaiveDate::from_ymd_opt(year, month, d))
        .collect()
}

fn week_start(date: NaiveDate, wkst: Weekday) -> NaiveDate {
    let back = (7 + date.weekday().num_days_from_monday() - wkst.num_days_from_monday()) % 7;
    date - Duration::days(i64::from(back))
}

// ---------------------------------------------------------------------------
// Generator lokaler Termin-Tage
// ---------------------------------------------------------------------------

/// Erzeugt die Kalendertage einer Serie in aufsteigender Reihenfolge.
struct DayGenerator<'a> {
    rule: &'a RRule,
    dtstart: NaiveDate,
    period: i64,
    buffer: VecDeque<NaiveDate>,
    emitted: u32,
    empty_streak: u32,
}

const MAX_EMPTY_PERIODS: u32 = 2000;

impl<'a> DayGenerator<'a> {
    fn new(rule: &'a RRule, dtstart: NaiveDate, first_period: i64) -> Self {
        Self {
            rule,
            dtstart,
            period: first_period,
            buffer: VecDeque::new(),
            emitted: 0,
            empty_streak: 0,
        }
    }

    fn passes_limits(&self, date: NaiveDate) -> bool {
        let r = self.rule;
        if !r.by_month.is_empty() && !r.by_month.contains(&date.month()) {
            return false;
        }
        if r.freq == Freq::Daily {
            if !r.by_monthday.is_empty() {
                let dim = i32::try_from(days_in_month(date.year(), date.month())).unwrap_or(31);
                let day = i32::try_from(date.day()).unwrap_or(0);
                if !r
                    .by_monthday
                    .iter()
                    .any(|n| *n == day || *n == day - dim - 1)
                {
                    return false;
                }
            }
            if !r.by_day.is_empty() && !r.by_day.iter().any(|b| b.weekday == date.weekday()) {
                return false;
            }
        }
        true
    }

    fn fill(&mut self) -> bool {
        let r = self.rule;
        let step = i64::from(r.interval);
        let k = self.period;
        self.period += 1;
        let mut dates: Vec<NaiveDate> = Vec::new();
        match r.freq {
            Freq::Hourly => {
                // Stunden-Serien expandieren über `Series::hourly_starts_in`.
            }
            Freq::Daily => {
                if let Some(d) = self.dtstart.checked_add_signed(Duration::days(k * step)) {
                    dates.push(d);
                }
            }
            Freq::Weekly => {
                let base = week_start(self.dtstart, r.wkst) + Duration::days(k * step * 7);
                let weekdays: Vec<Weekday> = if r.by_day.is_empty() {
                    vec![self.dtstart.weekday()]
                } else {
                    r.by_day.iter().map(|b| b.weekday).collect()
                };
                for w in weekdays {
                    let offset = (7 + w.num_days_from_monday() - r.wkst.num_days_from_monday()) % 7;
                    dates.push(base + Duration::days(i64::from(offset)));
                }
            }
            Freq::Monthly => {
                let (y, m) = month_add(self.dtstart.year(), self.dtstart.month(), k * step);
                dates = month_days(y, m, &r.by_monthday, &r.by_day, self.dtstart.day());
            }
            Freq::Yearly => {
                let year = self.dtstart.year() + i32::try_from(k * step).unwrap_or(i32::MAX / 2);
                let months: Vec<u32> = if r.by_month.is_empty() {
                    vec![self.dtstart.month()]
                } else {
                    r.by_month.clone()
                };
                for m in months {
                    dates.extend(month_days(
                        year,
                        m,
                        &r.by_monthday,
                        &r.by_day,
                        self.dtstart.day(),
                    ));
                }
            }
        }
        dates.sort_unstable();
        dates.dedup();
        let mut produced = false;
        for d in dates {
            if d >= self.dtstart && self.passes_limits(d) {
                self.buffer.push_back(d);
                produced = true;
            }
        }
        produced
    }
}

impl Iterator for DayGenerator<'_> {
    type Item = NaiveDate;

    fn next(&mut self) -> Option<NaiveDate> {
        if self.rule.count.is_some_and(|c| self.emitted >= c) {
            return None;
        }
        while self.buffer.is_empty() {
            if self.fill() {
                self.empty_streak = 0;
            } else {
                self.empty_streak += 1;
                if self.empty_streak > MAX_EMPTY_PERIODS {
                    return None;
                }
            }
        }
        self.emitted += 1;
        self.buffer.pop_front()
    }
}

/// Frühester Periodenindex, der noch Termine ab `from` enthalten kann (konservativ).
fn first_period(rule: &RRule, dtstart: NaiveDate, from: NaiveDate) -> i64 {
    if rule.count.is_some() || from <= dtstart {
        return 0;
    }
    let step = i64::from(rule.interval);
    let periods = match rule.freq {
        Freq::Hourly => (from - dtstart).num_days() * 24 / step,
        Freq::Daily => (from - dtstart).num_days() / step,
        Freq::Weekly => (from - dtstart).num_days() / 7 / step,
        Freq::Monthly => {
            let months = i64::from(from.year() - dtstart.year()) * 12 + i64::from(from.month())
                - i64::from(dtstart.month());
            months / step
        }
        Freq::Yearly => i64::from(from.year() - dtstart.year()) / step,
    };
    (periods - 1).max(0)
}

// ---------------------------------------------------------------------------
// Zeitzonen-sichere Auflösung & Serien-Expansion
// ---------------------------------------------------------------------------

pub fn parse_tz(name: &str) -> CoreResult<Tz> {
    name.parse::<Tz>()
        .map_err(|_| CoreError::validation("timezone", format!("Unbekannte IANA-Zeitzone: {name}")))
}

/// Wandzeit → UTC. Mehrdeutige Zeiten (Herbst) nehmen die frühere Instanz, Zeiten in
/// der Lücke (Frühling) werden mit dem Offset vor der Umstellung gedeutet
/// (02:30 → 03:30 Sommerzeit), wie in RFC 5545 §3.3.5 beschrieben.
pub fn resolve_local(tz: Tz, local: NaiveDateTime) -> DateTime<Utc> {
    match tz.from_local_datetime(&local) {
        LocalResult::Single(dt) => dt.with_timezone(&Utc),
        LocalResult::Ambiguous(first, _) => first.with_timezone(&Utc),
        LocalResult::None => {
            let before = local - Duration::days(1);
            let offset = match tz.from_local_datetime(&before) {
                LocalResult::Single(dt) => dt.offset().fix(),
                LocalResult::Ambiguous(dt, _) => dt.offset().fix(),
                LocalResult::None => Utc.fix(),
            };
            Utc.from_utc_datetime(&(local - Duration::seconds(i64::from(offset.local_minus_utc()))))
        }
    }
}

/// Eine konkrete Termin-Instanz (UTC).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Occurrence {
    pub start: DateTime<Utc>,
    pub end: DateTime<Utc>,
}

/// Beschreibung einer Serie (Master-Termin + Regel).
#[derive(Debug, Clone)]
pub struct Series {
    pub rule: RRule,
    pub tz: Tz,
    pub start: DateTime<Utc>,
    pub end: DateTime<Utc>,
    pub all_day: bool,
    /// UTC-Startzeiten ausgenommener Instanzen (`EXDATE`, ersetzte Einzelinstanzen).
    pub exceptions: Vec<DateTime<Utc>>,
}

impl Series {
    fn duration_days(&self) -> i64 {
        let s = self.start.with_timezone(&self.tz).date_naive();
        let e = self.end.with_timezone(&self.tz).date_naive();
        (e - s).num_days().max(1)
    }

    fn build(&self, date: NaiveDate) -> Option<Occurrence> {
        let local_start = self.start.with_timezone(&self.tz).time();
        if self.all_day {
            let start = resolve_local(self.tz, date.and_time(NaiveTime::MIN));
            let end_date = date.checked_add_signed(Duration::days(self.duration_days()))?;
            let end = resolve_local(self.tz, end_date.and_time(NaiveTime::MIN));
            Some(Occurrence { start, end })
        } else {
            let start = resolve_local(self.tz, date.and_time(local_start));
            Some(Occurrence {
                start,
                end: start + (self.end - self.start),
            })
        }
    }

    fn is_excluded(&self, start: DateTime<Utc>) -> bool {
        self.exceptions.contains(&start)
    }

    fn past_until(&self, occ: &Occurrence, date: NaiveDate) -> bool {
        match self.rule.until {
            Some(Until::Date(d)) => date > d,
            Some(Until::Instant(i)) => occ.start > i,
            None => false,
        }
    }

    /// Instanzen mit Beginn in `[from, to)`; Ausnahmen sind bereits entfernt.
    /// `limit` begrenzt die Anzahl als Schutz vor Endlosregeln.
    pub fn starts_in(
        &self,
        from: DateTime<Utc>,
        to: DateTime<Utc>,
        limit: usize,
    ) -> Vec<Occurrence> {
        if self.rule.freq == Freq::Hourly {
            return self.hourly_starts_in(from, to, limit);
        }
        let dtstart = self.start.with_timezone(&self.tz).date_naive();
        let from_local = (from - Duration::days(2))
            .with_timezone(&self.tz)
            .date_naive();
        let to_local = (to + Duration::days(2))
            .with_timezone(&self.tz)
            .date_naive();
        let first = first_period(&self.rule, dtstart, from_local);
        let mut out = Vec::new();
        for date in DayGenerator::new(&self.rule, dtstart, first) {
            if date > to_local {
                break;
            }
            let Some(occ) = self.build(date) else { break };
            if self.past_until(&occ, date) {
                break;
            }
            if occ.start >= to {
                break;
            }
            if occ.start >= from && !self.is_excluded(occ.start) {
                out.push(occ);
                if out.len() >= limit {
                    break;
                }
            }
        }
        out
    }

    /// Stündliche Expansion in lokaler Wandzeit (DST-sicher über `resolve_local`).
    fn hourly_starts_in(
        &self,
        from: DateTime<Utc>,
        to: DateTime<Utc>,
        limit: usize,
    ) -> Vec<Occurrence> {
        let step_h = i64::from(self.rule.interval.max(1));
        let dtstart_local = self.start.with_timezone(&self.tz).naive_local();
        let from_local = from.with_timezone(&self.tz).naive_local();
        // Bei COUNT immer ab DTSTART zählen (wie DayGenerator::first_period).
        let first_k = if self.rule.count.is_some() || from_local <= dtstart_local {
            0_i64
        } else {
            let hours = (from_local - dtstart_local).num_hours();
            ((hours / step_h) - 1).max(0)
        };
        let max_iters = limit.saturating_mul(4).max(10_000);
        let mut out = Vec::new();
        for (emitted, k) in (first_k..).take(max_iters).enumerate() {
            if self.rule.count.is_some_and(|c| (emitted as u32) >= c) {
                break;
            }
            let local = dtstart_local + Duration::hours(k * step_h);
            let start = resolve_local(self.tz, local);
            let occ = Occurrence {
                start,
                end: start + (self.end - self.start),
            };
            let date = local.date();
            if self.past_until(&occ, date) {
                break;
            }
            if occ.start >= to {
                break;
            }
            if occ.start >= from && !self.is_excluded(occ.start) {
                out.push(occ);
                if out.len() >= limit {
                    break;
                }
            }
        }
        out
    }

    /// Instanzen, die `[from, to)` zeitlich überschneiden.
    pub fn overlapping(
        &self,
        from: DateTime<Utc>,
        to: DateTime<Utc>,
        limit: usize,
    ) -> Vec<Occurrence> {
        let lookback = (self.end - self.start) + Duration::days(1);
        self.starts_in(from - lookback, to, limit)
            .into_iter()
            .filter(|o| o.end > from || (o.end == o.start && o.start >= from))
            .collect()
    }

    /// Erste Instanz mit Beginn ab `at` (innerhalb von ~6 Jahren).
    pub fn next_start_at_or_after(&self, at: DateTime<Utc>) -> Option<Occurrence> {
        let mut from = at;
        for _ in 0..6 {
            let to = from + Duration::days(366);
            if let Some(first) = self.starts_in(from, to, 1).into_iter().next() {
                return Some(first);
            }
            from = to;
        }
        None
    }
}

/// Verschiebt einen UTC-Zeitpunkt um eine Wandzeit-Differenz in `tz` (DST-sicher).
pub fn shift_wall(tz: Tz, at: DateTime<Utc>, delta: Duration) -> DateTime<Utc> {
    resolve_local(tz, at.with_timezone(&tz).naive_local() + delta)
}

/// Wandzeit-Differenz `to - from` in `tz`.
pub fn wall_delta(tz: Tz, from: DateTime<Utc>, to: DateTime<Utc>) -> Duration {
    to.with_timezone(&tz).naive_local() - from.with_timezone(&tz).naive_local()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn utc(s: &str) -> DateTime<Utc> {
        DateTime::parse_from_rfc3339(s).unwrap().with_timezone(&Utc)
    }

    fn series(rrule: &str, start: &str, end: &str, tz: &str, all_day: bool) -> Series {
        Series {
            rule: RRule::parse(rrule).unwrap(),
            tz: parse_tz(tz).unwrap(),
            start: utc(start),
            end: utc(end),
            all_day,
            exceptions: Vec::new(),
        }
    }

    fn local_times(s: &Series, from: &str, to: &str) -> Vec<String> {
        s.starts_in(utc(from), utc(to), 1000)
            .into_iter()
            .map(|o| {
                o.start
                    .with_timezone(&s.tz)
                    .format("%Y-%m-%d %H:%M")
                    .to_string()
            })
            .collect()
    }

    #[test]
    fn parses_and_canonicalises() {
        let r = RRule::parse("RRULE:FREQ=WEEKLY;BYDAY=FR,MO;INTERVAL=2;COUNT=5").unwrap();
        assert_eq!(r.to_text(), "FREQ=WEEKLY;INTERVAL=2;BYDAY=MO,FR;COUNT=5");
        assert_eq!(
            RRule::parse("FREQ=MONTHLY;BYDAY=-1FR").unwrap().to_text(),
            "FREQ=MONTHLY;BYDAY=-1FR"
        );
        assert_eq!(
            RRule::parse("FREQ=HOURLY").unwrap().to_text(),
            "FREQ=HOURLY"
        );
        assert_eq!(
            RRule::parse("FREQ=HOURLY;INTERVAL=2;COUNT=4")
                .unwrap()
                .to_text(),
            "FREQ=HOURLY;INTERVAL=2;COUNT=4"
        );
        assert!(RRule::parse("FREQ=HOURLY;BYDAY=MO").is_err());
        assert!(RRule::parse("FREQ=MONTHLY;BYSETPOS=1").is_err());
        assert!(RRule::parse("FREQ=DAILY;COUNT=3;UNTIL=20260101").is_err());
        assert!(RRule::parse("INTERVAL=2").is_err());
        assert!(RRule::parse("FREQ=DAILY;INTERVAL=0").is_err());
        assert!(RRule::parse("FREQ=WEEKLY;BYDAY=1MO").is_err());
    }

    #[test]
    fn hourly_expands_in_wall_time() {
        let s = series(
            "FREQ=HOURLY;INTERVAL=2;COUNT=4",
            "2026-12-01T08:00:00Z", // 09:00 CET
            "2026-12-01T08:30:00Z",
            "Europe/Berlin",
            false,
        );
        let times = local_times(&s, "2026-12-01T00:00:00Z", "2026-12-02T00:00:00Z");
        assert_eq!(
            times,
            [
                "2026-12-01 09:00",
                "2026-12-01 11:00",
                "2026-12-01 13:00",
                "2026-12-01 15:00"
            ]
        );
        let plain = series(
            "FREQ=HOURLY",
            "2026-12-01T22:30:00Z", // 23:30 CET
            "2026-12-01T23:00:00Z",
            "Europe/Berlin",
            false,
        );
        // bis 02:00Z inkl. 01:30Z (= 02:30 CET), exklusiv 02:00Z
        let overnight = local_times(&plain, "2026-12-01T22:00:00Z", "2026-12-02T02:00:00Z");
        assert_eq!(
            overnight,
            [
                "2026-12-01 23:30",
                "2026-12-02 00:30",
                "2026-12-02 01:30",
                "2026-12-02 02:30"
            ]
        );
    }

    #[test]
    fn daily_keeps_local_time_across_dst_change() {
        // Sommerzeit beginnt in Europa am 29.03.2026 (02:00 → 03:00).
        let s = series(
            "FREQ=DAILY",
            "2026-03-27T08:00:00Z", // 09:00 CET
            "2026-03-27T09:00:00Z",
            "Europe/Berlin",
            false,
        );
        let times = local_times(&s, "2026-03-27T00:00:00Z", "2026-03-31T00:00:00Z");
        assert_eq!(
            times,
            [
                "2026-03-27 09:00",
                "2026-03-28 09:00",
                "2026-03-29 09:00",
                "2026-03-30 09:00"
            ]
        );
        let occ = s.starts_in(utc("2026-03-30T00:00:00Z"), utc("2026-03-31T00:00:00Z"), 10);
        assert_eq!(
            occ[0].start,
            utc("2026-03-30T07:00:00Z"),
            "09:00 CEST = 07:00Z"
        );
        assert_eq!(occ[0].end - occ[0].start, Duration::hours(1));
    }

    #[test]
    fn autumn_change_keeps_wall_time() {
        let s = series(
            "FREQ=WEEKLY",
            "2026-10-20T07:00:00Z", // 09:00 CEST
            "2026-10-20T08:00:00Z",
            "Europe/Berlin",
            false,
        );
        let times = local_times(&s, "2026-10-20T00:00:00Z", "2026-11-10T00:00:00Z");
        assert_eq!(
            times,
            ["2026-10-20 09:00", "2026-10-27 09:00", "2026-11-03 09:00"]
        );
    }

    #[test]
    fn nonexistent_local_time_moves_past_the_gap() {
        // 02:30 existiert am 29.03.2026 in Berlin nicht.
        let s = series(
            "FREQ=DAILY",
            "2026-03-28T01:30:00Z", // 02:30 CET
            "2026-03-28T02:00:00Z",
            "Europe/Berlin",
            false,
        );
        let occ = s.starts_in(utc("2026-03-29T00:00:00Z"), utc("2026-03-30T00:00:00Z"), 10);
        assert_eq!(occ[0].start, utc("2026-03-29T01:30:00Z"), "03:30 CEST");
    }

    #[test]
    fn weekly_byday_and_interval() {
        let s = series(
            "FREQ=WEEKLY;INTERVAL=2;BYDAY=MO,FR",
            "2026-01-05T08:00:00Z", // Mo
            "2026-01-05T09:00:00Z",
            "Europe/Berlin",
            false,
        );
        let times = local_times(&s, "2026-01-01T00:00:00Z", "2026-02-10T00:00:00Z");
        assert_eq!(
            times,
            [
                "2026-01-05 09:00",
                "2026-01-09 09:00",
                "2026-01-19 09:00",
                "2026-01-23 09:00",
                "2026-02-02 09:00",
                "2026-02-06 09:00",
            ]
        );
    }

    #[test]
    fn monthly_31st_skips_short_months_and_last_day_works() {
        let s = series(
            "FREQ=MONTHLY;BYMONTHDAY=31",
            "2026-01-31T09:00:00Z",
            "2026-01-31T10:00:00Z",
            "UTC",
            false,
        );
        let times = local_times(&s, "2026-01-01T00:00:00Z", "2026-06-01T00:00:00Z");
        assert_eq!(
            times,
            ["2026-01-31 09:00", "2026-03-31 09:00", "2026-05-31 09:00"]
        );

        let last = series(
            "FREQ=MONTHLY;BYMONTHDAY=-1",
            "2026-01-31T09:00:00Z",
            "2026-01-31T10:00:00Z",
            "UTC",
            false,
        );
        let times = local_times(&last, "2026-01-01T00:00:00Z", "2026-05-01T00:00:00Z");
        assert_eq!(
            times,
            [
                "2026-01-31 09:00",
                "2026-02-28 09:00",
                "2026-03-31 09:00",
                "2026-04-30 09:00"
            ]
        );
    }

    #[test]
    fn monthly_ordinal_weekday() {
        // Zweiter Dienstag und letzter Freitag.
        let s = series(
            "FREQ=MONTHLY;BYDAY=2TU,-1FR",
            "2026-01-13T09:00:00Z",
            "2026-01-13T10:00:00Z",
            "UTC",
            false,
        );
        let times = local_times(&s, "2026-01-01T00:00:00Z", "2026-03-01T00:00:00Z");
        assert_eq!(
            times,
            [
                "2026-01-13 09:00",
                "2026-01-30 09:00",
                "2026-02-10 09:00",
                "2026-02-27 09:00"
            ]
        );
    }

    #[test]
    fn yearly_feb_29_only_in_leap_years() {
        let s = series(
            "FREQ=YEARLY",
            "2024-02-29T09:00:00Z",
            "2024-02-29T10:00:00Z",
            "UTC",
            false,
        );
        let times = local_times(&s, "2024-01-01T00:00:00Z", "2033-01-01T00:00:00Z");
        assert_eq!(
            times,
            ["2024-02-29 09:00", "2028-02-29 09:00", "2032-02-29 09:00"]
        );
    }

    #[test]
    fn count_until_and_exceptions() {
        let mut s = series(
            "FREQ=DAILY;COUNT=4",
            "2026-06-01T08:00:00Z",
            "2026-06-01T09:00:00Z",
            "Europe/Berlin",
            false,
        );
        assert_eq!(
            local_times(&s, "2026-01-01T00:00:00Z", "2027-01-01T00:00:00Z").len(),
            4
        );
        // Ausnahme reduziert COUNT nicht (RFC 5545).
        s.exceptions.push(utc("2026-06-02T08:00:00Z"));
        let times = local_times(&s, "2026-01-01T00:00:00Z", "2027-01-01T00:00:00Z");
        assert_eq!(
            times,
            ["2026-06-01 10:00", "2026-06-03 10:00", "2026-06-04 10:00"]
        );

        let until = series(
            "FREQ=DAILY;UNTIL=20260603",
            "2026-06-01T08:00:00Z",
            "2026-06-01T09:00:00Z",
            "Europe/Berlin",
            false,
        );
        assert_eq!(
            local_times(&until, "2026-01-01T00:00:00Z", "2027-01-01T00:00:00Z").len(),
            3
        );
    }

    #[test]
    fn all_day_series_spans_days_and_survives_dst() {
        let s = series(
            "FREQ=WEEKLY",
            "2026-03-22T23:00:00Z", // 23.03. 00:00 CET
            "2026-03-24T23:00:00Z", // bis 25.03. 00:00 (2 Tage)
            "Europe/Berlin",
            true,
        );
        let occ = s.starts_in(utc("2026-03-29T00:00:00Z"), utc("2026-04-02T00:00:00Z"), 10);
        assert_eq!(occ.len(), 1);
        assert_eq!(
            occ[0].start,
            utc("2026-03-29T22:00:00Z"),
            "30.03. 00:00 CEST"
        );
        assert_eq!(occ[0].end, utc("2026-03-31T22:00:00Z"), "01.04. 00:00 CEST");
    }

    #[test]
    fn overlapping_finds_long_running_instance_started_before_range() {
        let s = series(
            "FREQ=DAILY",
            "2026-06-01T22:00:00Z",
            "2026-06-02T02:00:00Z",
            "UTC",
            false,
        );
        let hits = s.overlapping(utc("2026-06-05T00:00:00Z"), utc("2026-06-05T01:00:00Z"), 10);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].start, utc("2026-06-04T22:00:00Z"));
    }

    #[test]
    fn far_future_ranges_are_fast_and_correct() {
        let s = series(
            "FREQ=DAILY;INTERVAL=3",
            "2020-01-01T08:00:00Z",
            "2020-01-01T09:00:00Z",
            "UTC",
            false,
        );
        let hits = s.starts_in(
            utc("2035-01-01T00:00:00Z"),
            utc("2035-01-10T00:00:00Z"),
            100,
        );
        assert!(!hits.is_empty());
        let days = (hits[0].start - s.start).num_days();
        assert_eq!(days % 3, 0);
    }

    #[test]
    fn next_start_finds_following_occurrence() {
        let s = series(
            "FREQ=MONTHLY;BYMONTHDAY=15",
            "2026-01-15T09:00:00Z",
            "2026-01-15T10:00:00Z",
            "UTC",
            false,
        );
        let next = s
            .next_start_at_or_after(utc("2026-03-16T00:00:00Z"))
            .unwrap();
        assert_eq!(next.start, utc("2026-04-15T09:00:00Z"));
        let none = series(
            "FREQ=DAILY;COUNT=2",
            "2026-01-01T09:00:00Z",
            "2026-01-01T10:00:00Z",
            "UTC",
            false,
        );
        assert!(none
            .next_start_at_or_after(utc("2026-02-01T00:00:00Z"))
            .is_none());
    }

    #[test]
    fn wall_shift_is_dst_safe() {
        let tz = parse_tz("Europe/Berlin").unwrap();
        let at = utc("2026-03-28T08:00:00Z"); // 09:00 CET
        let shifted = shift_wall(tz, at, Duration::days(2));
        assert_eq!(
            shifted,
            utc("2026-03-30T07:00:00Z"),
            "weiter 09:00 Ortszeit"
        );
        assert_eq!(wall_delta(tz, at, shifted), Duration::days(2));
    }
}
