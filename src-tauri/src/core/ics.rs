//! iCalendar (RFC 5545): Parser und Serializer für `VEVENT` ohne Datenbankbezug.
//!
//! Unterstützt: `UID`, `SUMMARY`, `DESCRIPTION`, `LOCATION`, `DTSTART`/`DTEND`/`DURATION`
//! (Datum, UTC, `TZID`, schwebend), `RRULE`, `EXDATE`, `RECURRENCE-ID`, `STATUS`,
//! `VALARM`/`TRIGGER` (relativ vor Beginn) sowie die private Farbe `X-TASKDOCK-COLOR`.
//! Andere Komponenten (`VTODO`, `VJOURNAL`, `VTIMEZONE` …) werden übersprungen.

use chrono::{DateTime, Duration, NaiveDate, NaiveDateTime, Utc};
use chrono_tz::Tz;

use super::recurrence_engine as engine;

/// Zeitwert einer Eigenschaft in der Darstellung der Datei.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IcsTime {
    Date(NaiveDate),
    Utc(DateTime<Utc>),
    Zoned { tzid: String, local: NaiveDateTime },
    Floating(NaiveDateTime),
}

impl IcsTime {
    pub fn is_date(&self) -> bool {
        matches!(self, Self::Date(_))
    }

    /// UTC-Instant; schwebende und unbekannte Zonen werden in `fallback` gedeutet.
    pub fn resolve(&self, fallback: Tz, warnings: &mut Vec<String>) -> DateTime<Utc> {
        match self {
            Self::Date(d) => engine::resolve_local(fallback, d.and_time(chrono::NaiveTime::MIN)),
            Self::Utc(dt) => *dt,
            Self::Floating(local) => engine::resolve_local(fallback, *local),
            Self::Zoned { tzid, local } => match resolve_tzid(tzid) {
                Some(tz) => engine::resolve_local(tz, *local),
                None => {
                    warnings.push(format!(
                        "Unbekannte Zeitzone „{tzid}“ – als {} interpretiert",
                        fallback.name()
                    ));
                    engine::resolve_local(fallback, *local)
                }
            },
        }
    }

    pub fn tz(&self) -> Option<Tz> {
        match self {
            Self::Zoned { tzid, .. } => resolve_tzid(tzid),
            _ => None,
        }
    }
}

const WINDOWS_ZONES: &[(&str, &str)] = &[
    ("W. Europe Standard Time", "Europe/Berlin"),
    ("Central Europe Standard Time", "Europe/Budapest"),
    ("Central European Standard Time", "Europe/Warsaw"),
    ("Romance Standard Time", "Europe/Paris"),
    ("GMT Standard Time", "Europe/London"),
    ("E. Europe Standard Time", "Europe/Chisinau"),
    ("FLE Standard Time", "Europe/Kiev"),
    ("Eastern Standard Time", "America/New_York"),
    ("Central Standard Time", "America/Chicago"),
    ("Mountain Standard Time", "America/Denver"),
    ("Pacific Standard Time", "America/Los_Angeles"),
    ("UTC", "UTC"),
];

pub fn resolve_tzid(tzid: &str) -> Option<Tz> {
    let trimmed = tzid.trim().trim_matches('"');
    if let Ok(tz) = trimmed.parse::<Tz>() {
        return Some(tz);
    }
    if let Some((_, name)) = WINDOWS_ZONES.iter().find(|(win, _)| *win == trimmed) {
        return name.parse().ok();
    }
    // Globale IDs wie `/mozilla.org/20050126_1/Europe/Berlin`: Suffix probieren.
    let parts: Vec<&str> = trimmed.trim_start_matches('/').split('/').collect();
    (0..parts.len())
        .map(|i| parts[i..].join("/"))
        .find_map(|candidate| candidate.parse::<Tz>().ok())
}

#[derive(Debug, Clone, Default)]
pub struct IcsEvent {
    pub uid: Option<String>,
    pub summary: String,
    pub description: String,
    pub location: String,
    pub start: Option<IcsTime>,
    pub end: Option<IcsTime>,
    pub duration: Option<Duration>,
    pub rrule: Option<String>,
    pub exdates: Vec<IcsTime>,
    pub recurrence_id: Option<IcsTime>,
    pub status: Option<String>,
    pub color: Option<String>,
    /// Minuten vor Beginn (aus `VALARM`/`TRIGGER`).
    pub alarm_minutes: Option<u32>,
}

#[derive(Debug, Default)]
pub struct IcsParse {
    pub events: Vec<IcsEvent>,
    pub warnings: Vec<String>,
}

// ---------------------------------------------------------------------------
// Parser
// ---------------------------------------------------------------------------

/// Hebt Zeilenfaltungen (CRLF/LF + Leerzeichen/Tab) auf.
fn unfold(text: &str) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for raw in text.lines() {
        if let Some(rest) = raw.strip_prefix([' ', '\t']) {
            if let Some(last) = lines.last_mut() {
                last.push_str(rest);
                continue;
            }
        }
        lines.push(raw.to_string());
    }
    lines
}

struct Property {
    name: String,
    params: Vec<(String, String)>,
    value: String,
}

impl Property {
    fn param(&self, key: &str) -> Option<&str> {
        self.params
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }
}

fn parse_property(line: &str) -> Option<Property> {
    let mut in_quotes = false;
    let colon = line.char_indices().find_map(|(i, c)| {
        match c {
            '"' => in_quotes = !in_quotes,
            ':' if !in_quotes => return Some(i),
            _ => {}
        }
        None
    })?;
    let (head, value) = line.split_at(colon);
    let value = &value[1..];
    let mut parts: Vec<String> = Vec::new();
    let mut current = String::new();
    let mut quoted = false;
    for c in head.chars() {
        match c {
            '"' => {
                quoted = !quoted;
            }
            ';' if !quoted => parts.push(std::mem::take(&mut current)),
            _ => current.push(c),
        }
    }
    parts.push(current);
    let name = parts.remove(0).to_ascii_uppercase();
    let params = parts
        .into_iter()
        .filter_map(|p| {
            p.split_once('=')
                .map(|(k, v)| (k.to_ascii_uppercase(), v.to_string()))
        })
        .collect();
    Some(Property {
        name,
        params,
        value: value.to_string(),
    })
}

fn unescape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut chars = value.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('n' | 'N') => out.push('\n'),
            Some(other) => out.push(other),
            None => out.push('\\'),
        }
    }
    out
}

fn parse_time(prop: &Property, warnings: &mut Vec<String>) -> Vec<IcsTime> {
    let is_date = prop
        .param("VALUE")
        .is_some_and(|v| v.eq_ignore_ascii_case("DATE"));
    prop.value
        .split(',')
        .filter(|v| !v.trim().is_empty())
        .filter_map(|raw| {
            let raw = raw.trim();
            let parsed = if is_date || raw.len() == 8 {
                NaiveDate::parse_from_str(raw, "%Y%m%d")
                    .ok()
                    .map(IcsTime::Date)
            } else if let Some(utc) = raw.strip_suffix('Z') {
                NaiveDateTime::parse_from_str(utc, "%Y%m%dT%H%M%S")
                    .ok()
                    .map(|dt| IcsTime::Utc(DateTime::from_naive_utc_and_offset(dt, Utc)))
            } else {
                NaiveDateTime::parse_from_str(raw, "%Y%m%dT%H%M%S")
                    .ok()
                    .map(|local| match prop.param("TZID") {
                        Some(tzid) => IcsTime::Zoned {
                            tzid: tzid.to_string(),
                            local,
                        },
                        None => IcsTime::Floating(local),
                    })
            };
            if parsed.is_none() {
                warnings.push(format!("Ungültiger Zeitwert bei {}: {raw}", prop.name));
            }
            parsed
        })
        .collect()
}

/// ISO-8601-Dauer wie `P1D`, `PT1H30M`, `-PT15M`, `P1W`; liefert Vorzeichen-behaftet.
pub fn parse_duration(value: &str) -> Option<Duration> {
    let value = value.trim();
    let (negative, rest) = match value.strip_prefix('-') {
        Some(r) => (true, r),
        None => (false, value.strip_prefix('+').unwrap_or(value)),
    };
    let rest = rest.strip_prefix('P')?;
    let mut total = Duration::zero();
    let mut number = String::new();
    let mut in_time = false;
    for c in rest.chars() {
        match c {
            'T' => in_time = true,
            '0'..='9' => number.push(c),
            unit => {
                let n: i64 = number.parse().ok()?;
                number.clear();
                total += match (unit, in_time) {
                    ('W', false) => Duration::weeks(n),
                    ('D', false) => Duration::days(n),
                    ('H', true) => Duration::hours(n),
                    ('M', true) => Duration::minutes(n),
                    ('S', true) => Duration::seconds(n),
                    _ => return None,
                };
            }
        }
    }
    if !number.is_empty() {
        return None;
    }
    Some(if negative { -total } else { total })
}

pub fn parse(text: &str) -> IcsParse {
    let mut out = IcsParse::default();
    let mut event: Option<IcsEvent> = None;
    let mut in_alarm = false;
    let mut skip_depth = 0usize;
    let mut skipped: Vec<String> = Vec::new();

    for line in unfold(text) {
        if line.trim().is_empty() {
            continue;
        }
        let Some(prop) = parse_property(&line) else {
            out.warnings
                .push(format!("Zeile ohne Doppelpunkt ignoriert: {line}"));
            continue;
        };
        let value_upper = prop.value.trim().to_ascii_uppercase();
        match (prop.name.as_str(), value_upper.as_str()) {
            ("BEGIN", "VEVENT") if skip_depth == 0 => {
                event = Some(IcsEvent::default());
                continue;
            }
            ("BEGIN", "VALARM") if event.is_some() && skip_depth == 0 => {
                in_alarm = true;
                continue;
            }
            ("BEGIN", other) if event.is_none() && other != "VCALENDAR" => {
                skip_depth += 1;
                if skip_depth == 1 && !skipped.iter().any(|s| s == other) {
                    skipped.push(other.to_string());
                }
                continue;
            }
            ("END", "VALARM") if skip_depth == 0 => {
                in_alarm = false;
                continue;
            }
            ("END", "VEVENT") if skip_depth == 0 => {
                if let Some(done) = event.take() {
                    out.events.push(done);
                }
                continue;
            }
            ("END", other) if event.is_none() && other != "VCALENDAR" => {
                skip_depth = skip_depth.saturating_sub(1);
                continue;
            }
            _ => {}
        }
        if skip_depth > 0 {
            continue;
        }
        let Some(ev) = event.as_mut() else { continue };
        if in_alarm {
            if prop.name == "TRIGGER" && prop.param("VALUE").is_none_or(|v| v == "DURATION") {
                let related_end = prop
                    .param("RELATED")
                    .is_some_and(|r| r.eq_ignore_ascii_case("END"));
                match parse_duration(&prop.value) {
                    Some(d) if d <= Duration::zero() && !related_end => {
                        let minutes = u32::try_from(-d.num_minutes()).unwrap_or(0);
                        ev.alarm_minutes.get_or_insert(minutes);
                    }
                    _ => out
                        .warnings
                        .push("VALARM-Auslöser nach Beginn/Ende wird nicht unterstützt".into()),
                }
            }
            continue;
        }
        match prop.name.as_str() {
            "UID" => ev.uid = Some(prop.value.trim().to_string()),
            "SUMMARY" => ev.summary = unescape(&prop.value),
            "DESCRIPTION" => ev.description = unescape(&prop.value),
            "LOCATION" => ev.location = unescape(&prop.value),
            "DTSTART" => ev.start = parse_time(&prop, &mut out.warnings).into_iter().next(),
            "DTEND" => ev.end = parse_time(&prop, &mut out.warnings).into_iter().next(),
            "DURATION" => ev.duration = parse_duration(&prop.value),
            "RRULE" => ev.rrule = Some(prop.value.trim().to_string()),
            "EXDATE" => ev.exdates.extend(parse_time(&prop, &mut out.warnings)),
            "RECURRENCE-ID" => {
                ev.recurrence_id = parse_time(&prop, &mut out.warnings).into_iter().next();
            }
            "STATUS" => ev.status = Some(prop.value.trim().to_ascii_uppercase()),
            "X-TASKDOCK-COLOR" | "COLOR" => {
                let v = prop.value.trim();
                if v.len() == 7
                    && v.starts_with('#')
                    && v[1..].chars().all(|c| c.is_ascii_hexdigit())
                {
                    ev.color = Some(v.to_ascii_uppercase());
                }
            }
            _ => {}
        }
    }
    if event.is_some() {
        out.warnings
            .push("Unvollständiges VEVENT am Dateiende verworfen".into());
    }
    for name in skipped.into_iter().filter(|n| n != "VTIMEZONE") {
        out.warnings
            .push(format!("Komponente {name} wird nicht importiert"));
    }
    out
}

// ---------------------------------------------------------------------------
// Serializer
// ---------------------------------------------------------------------------

/// Ein zu exportierender Termin bzw. eine Einzelinstanz.
#[derive(Debug, Clone)]
pub struct IcsOut {
    pub uid: String,
    pub summary: String,
    pub description: String,
    pub location: String,
    pub start: DateTime<Utc>,
    pub end: DateTime<Utc>,
    pub all_day: bool,
    pub tz: Tz,
    pub rrule: Option<String>,
    pub exdates: Vec<DateTime<Utc>>,
    pub recurrence_id: Option<DateTime<Utc>>,
    pub status: &'static str,
    pub color: Option<String>,
    pub reminder_minutes: Option<u32>,
    pub stamp: DateTime<Utc>,
}

fn escape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for c in value.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            ';' => out.push_str("\\;"),
            ',' => out.push_str("\\,"),
            '\n' => out.push_str("\\n"),
            '\r' => {}
            other => out.push(other),
        }
    }
    out
}

/// Faltet eine Zeile auf höchstens 75 Oktette (ohne UTF-8-Zeichen zu zerteilen).
fn fold(line: &str, out: &mut String) {
    let mut width = 0usize;
    for c in line.chars() {
        let len = c.len_utf8();
        if width + len > 75 {
            out.push_str("\r\n ");
            width = 1;
        }
        out.push(c);
        width += len;
    }
    out.push_str("\r\n");
}

fn utc_text(dt: DateTime<Utc>) -> String {
    dt.format("%Y%m%dT%H%M%SZ").to_string()
}

fn local_text(dt: DateTime<Utc>, tz: Tz) -> String {
    dt.with_timezone(&tz).format("%Y%m%dT%H%M%S").to_string()
}

fn date_text(dt: DateTime<Utc>, tz: Tz) -> String {
    dt.with_timezone(&tz).format("%Y%m%d").to_string()
}

fn trigger_text(minutes: u32) -> String {
    if minutes == 0 {
        "PT0S".into()
    } else if minutes.is_multiple_of(60 * 24) {
        format!("-P{}D", minutes / (60 * 24))
    } else if minutes.is_multiple_of(60) {
        format!("-PT{}H", minutes / 60)
    } else {
        format!("-PT{minutes}M")
    }
}

/// Serien (RRULE) und Einzelinstanzen verwenden `TZID`, damit Wiederholungen
/// über Zeitumstellungen hinweg in Ortszeit bleiben; einfache Termine gehen als UTC.
fn time_property(name: &str, at: DateTime<Utc>, event: &IcsOut, floating_tzid: bool) -> String {
    if event.all_day {
        format!("{name};VALUE=DATE:{}", date_text(at, event.tz))
    } else if floating_tzid {
        format!(
            "{name};TZID={}:{}",
            event.tz.name(),
            local_text(at, event.tz)
        )
    } else {
        format!("{name}:{}", utc_text(at))
    }
}

pub fn export(events: &[IcsOut]) -> String {
    let mut out = String::new();
    for line in [
        "BEGIN:VCALENDAR",
        "VERSION:2.0",
        "PRODID:-//TaskDock//Terminplanung//DE",
        "CALSCALE:GREGORIAN",
        "METHOD:PUBLISH",
    ] {
        fold(line, &mut out);
    }
    for ev in events {
        let zoned = ev.rrule.is_some() || ev.recurrence_id.is_some();
        fold("BEGIN:VEVENT", &mut out);
        fold(&format!("UID:{}", escape(&ev.uid)), &mut out);
        fold(&format!("DTSTAMP:{}", utc_text(ev.stamp)), &mut out);
        if let Some(rid) = ev.recurrence_id {
            fold(&time_property("RECURRENCE-ID", rid, ev, zoned), &mut out);
        }
        fold(&time_property("DTSTART", ev.start, ev, zoned), &mut out);
        fold(&time_property("DTEND", ev.end, ev, zoned), &mut out);
        fold(&format!("SUMMARY:{}", escape(&ev.summary)), &mut out);
        if !ev.description.is_empty() {
            fold(
                &format!("DESCRIPTION:{}", escape(&ev.description)),
                &mut out,
            );
        }
        if !ev.location.is_empty() {
            fold(&format!("LOCATION:{}", escape(&ev.location)), &mut out);
        }
        if let Some(rule) = &ev.rrule {
            fold(&format!("RRULE:{rule}"), &mut out);
        }
        for ex in &ev.exdates {
            fold(&time_property("EXDATE", *ex, ev, true), &mut out);
        }
        fold(&format!("STATUS:{}", ev.status), &mut out);
        if let Some(color) = &ev.color {
            fold(&format!("X-TASKDOCK-COLOR:{color}"), &mut out);
        }
        if let Some(minutes) = ev.reminder_minutes {
            fold("BEGIN:VALARM", &mut out);
            fold("ACTION:DISPLAY", &mut out);
            fold(&format!("DESCRIPTION:{}", escape(&ev.summary)), &mut out);
            fold(&format!("TRIGGER:{}", trigger_text(minutes)), &mut out);
            fold("END:VALARM", &mut out);
        }
        fold("END:VEVENT", &mut out);
    }
    fold("END:VCALENDAR", &mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_durations() {
        assert_eq!(parse_duration("PT1H30M"), Some(Duration::minutes(90)));
        assert_eq!(parse_duration("-PT15M"), Some(Duration::minutes(-15)));
        assert_eq!(parse_duration("P1W"), Some(Duration::weeks(1)));
        assert_eq!(parse_duration("-P1DT2H"), Some(-Duration::hours(26)));
        assert_eq!(parse_duration("PT0S"), Some(Duration::zero()));
        assert_eq!(parse_duration("15M"), None);
        assert_eq!(parse_duration("PT5"), None);
    }

    #[test]
    fn unfolds_and_unescapes() {
        let text = "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:a\r\nSUMMARY:Haupt\r\n versammlung\\, Teil\\;2\r\nDESCRIPTION:Zeile1\\nZeile2\r\nDTSTART:20260518T093000Z\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        let parsed = parse(text);
        assert_eq!(parsed.events.len(), 1);
        assert_eq!(parsed.events[0].summary, "Hauptversammlung, Teil;2");
        assert_eq!(parsed.events[0].description, "Zeile1\nZeile2");
    }

    #[test]
    fn handles_quoted_tzid_and_unknown_zone() {
        let text = "BEGIN:VEVENT\nDTSTART;TZID=\"Europe/Berlin\":20260518T093000\nDTEND;TZID=Nowhere/Land:20260518T100000\nEND:VEVENT\n";
        let parsed = parse(text);
        let ev = &parsed.events[0];
        let mut warnings = Vec::new();
        let berlin: Tz = "Europe/Berlin".parse().unwrap();
        let start = ev.start.as_ref().unwrap().resolve(berlin, &mut warnings);
        assert_eq!(start.to_rfc3339(), "2026-05-18T07:30:00+00:00");
        assert!(warnings.is_empty());
        ev.end.as_ref().unwrap().resolve(berlin, &mut warnings);
        assert_eq!(warnings.len(), 1);
        assert!(resolve_tzid("W. Europe Standard Time").is_some());
        assert!(resolve_tzid("/mozilla.org/20050126_1/Europe/Berlin").is_some());
    }

    #[test]
    fn skips_other_components_and_reads_alarm() {
        let text = "BEGIN:VCALENDAR\nBEGIN:VTIMEZONE\nTZID:X\nBEGIN:STANDARD\nDTSTART:19700101T000000\nEND:STANDARD\nEND:VTIMEZONE\nBEGIN:VTODO\nSUMMARY:Aufgabe\nEND:VTODO\nBEGIN:VEVENT\nUID:1\nSUMMARY:Termin\nDTSTART;VALUE=DATE:20260518\nBEGIN:VALARM\nACTION:DISPLAY\nTRIGGER:-PT15M\nEND:VALARM\nEND:VEVENT\nEND:VCALENDAR\n";
        let parsed = parse(text);
        assert_eq!(parsed.events.len(), 1);
        assert_eq!(parsed.events[0].alarm_minutes, Some(15));
        assert!(parsed.events[0].start.as_ref().unwrap().is_date());
        assert!(parsed.warnings.iter().any(|w| w.contains("VTODO")));
    }

    #[test]
    fn export_folds_long_lines_and_escapes() {
        let tz: Tz = "Europe/Berlin".parse().unwrap();
        let at: DateTime<Utc> = "2026-05-18T07:30:00Z".parse().unwrap();
        let ev = IcsOut {
            uid: "x@y".into(),
            summary: "Äußerst; wichtig, Termin".into(),
            description: "a".repeat(200) + "\nzweite Zeile",
            location: String::new(),
            start: at,
            end: at + Duration::hours(1),
            all_day: false,
            tz,
            rrule: Some("FREQ=WEEKLY;BYDAY=MO".into()),
            exdates: vec![at + Duration::days(7)],
            recurrence_id: None,
            status: "CONFIRMED",
            color: Some("#3B82F6".into()),
            reminder_minutes: Some(90),
            stamp: at,
        };
        let text = export(&[ev]);
        assert!(text.contains("SUMMARY:Äußerst\\; wichtig\\, Termin\r\n"));
        assert!(text.contains("DTSTART;TZID=Europe/Berlin:20260518T093000\r\n"));
        assert!(text.contains("EXDATE;TZID=Europe/Berlin:20260525T093000\r\n"));
        assert!(
            text.contains("TRIGGER:-PT90M\r\n")
                || text.contains("TRIGGER:-PT1H30M\r\n")
                || text.contains("TRIGGER:-PT90M")
        );
        for line in text.split("\r\n") {
            assert!(line.len() <= 75, "zu lang: {line}");
        }
        let back = parse(&text);
        assert_eq!(
            back.events[0].description,
            format!("{}\nzweite Zeile", "a".repeat(200))
        );
        assert_eq!(back.events[0].alarm_minutes, Some(90));
    }
}
