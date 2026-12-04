//! Lokaler, deterministischer Quick-Capture-Parser (Deutsch/Englisch).
//!
//! Erkennt Modus-Präfix (`Aufgabe:`, `Termin:`, `Notiz:` …), geschützte Bereiche in
//! Anführungszeichen, `#tags`, `@kategorie`, Priorität, `~erinnerung`, absolute und
//! relative Daten (`morgen`, `Freitag`, `in 30 Minuten`, `in 2 Tagen`), Uhrzeiten,
//! Zeitspannen und Wiederholungen (`jeden Montag`, `täglich`). Jeder erkannte Span
//! wird mit UTF-16-Offsets für Chips/Highlighting zurückgegeben und lässt sich über
//! `DismissedToken` abwählen.

mod datetime_de_en;
mod recurrence_parse;

use std::sync::LazyLock;

use chrono::{Days, NaiveDate, NaiveDateTime, NaiveTime};
use regex::{Captures, Regex};
use serde::{Deserialize, Serialize};
use specta::Type;

use crate::core::models::ItemType;
use crate::core::task_recurrence::{self, RecurrenceSpec};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum TokenKind {
    ModePrefix,
    Tag,
    Category,
    Priority,
    Reminder,
    Date,
    Time,
    TimeRange,
    Recurrence,
    Url,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct ParsedToken {
    pub kind: TokenKind,
    /// Start/Ende als UTF-16-Offsets (passend zu JavaScript-String-Indizes).
    pub start: u32,
    pub end: u32,
    pub text: String,
}

/// Vom Nutzer abgewähltes Chip. Identifiziert über Art und Text (nicht über die
/// Position), damit die Abwahl beim Weitertippen stabil bleibt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct DismissedToken {
    pub kind: TokenKind,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct ParsedCapturePreview {
    pub item_type: ItemType,
    pub explicit_type: bool,
    pub title: String,
    /// Optionaler Aufgaben-Notiztext aus `Titel // Notiz`.
    pub task_note: Option<String>,
    pub tags: Vec<String>,
    pub category: Option<String>,
    /// 1 = niedrig, 2 = mittel, 3 = hoch
    pub priority: Option<u8>,
    pub reminder_minutes_before: Option<u32>,
    /// `YYYY-MM-DD`
    pub date: Option<String>,
    /// `HH:MM`
    pub start_time: Option<String>,
    /// `HH:MM`, nur bei Zeitspannen
    pub end_time: Option<String>,
    pub recurrence: Option<RecurrenceSpec>,
    /// Erkannte Bookmark-URL (Typ Link)
    pub url: Option<String>,
    pub tokens: Vec<ParsedToken>,
}

fn split_task_note(title: &str) -> (String, Option<String>) {
    let Some((head, note)) = title.split_once(" // ") else {
        return (title.trim().to_string(), None);
    };
    let head = head.trim();
    let note = note.trim();
    if head.is_empty() {
        return (title.trim().to_string(), None);
    }
    let note = (!note.is_empty()).then(|| note.to_string());
    (head.to_string(), note)
}

#[derive(Debug, Clone, PartialEq)]
enum Value {
    Mode(ItemType),
    Tag(String),
    Category(String),
    Priority(u8),
    Reminder(u32),
    Date(NaiveDate),
    /// Wochentagsangabe; ohne „nächsten“ gilt heute, rutscht aber eine Woche weiter,
    /// wenn die genannte Uhrzeit heute bereits vorbei ist.
    WeekdayDate {
        date: NaiveDate,
        roll_if_past: bool,
    },
    /// Datum und Uhrzeit zugleich (`in 30 Minuten`).
    Instant(NaiveDateTime),
    Time(NaiveTime),
    Range(NaiveTime, NaiveTime),
    Recurrence(RecurrenceSpec),
    Url(String),
}

const SLOT_DATE: u8 = 1;
const SLOT_TIME: u8 = 2;
const SLOT_RECURRENCE: u8 = 4;
const SLOT_PRIORITY: u8 = 8;
const SLOT_REMINDER: u8 = 16;

/// Jeder Slot darf nur einmal belegt werden; Tags und Kategorien sind mehrfach erlaubt.
fn slots(value: &Value) -> u8 {
    match value {
        Value::Date(_) | Value::WeekdayDate { .. } => SLOT_DATE,
        Value::Instant(_) => SLOT_DATE | SLOT_TIME,
        Value::Time(_) | Value::Range(..) => SLOT_TIME,
        Value::Recurrence(_) => SLOT_RECURRENCE,
        Value::Priority(_) => SLOT_PRIORITY,
        Value::Reminder(_) => SLOT_REMINDER,
        Value::Mode(_) | Value::Tag(_) | Value::Category(_) | Value::Url(_) => 0,
    }
}

#[derive(Debug, Clone)]
struct Span {
    start: usize,
    end: usize,
    kind: TokenKind,
    value: Value,
}

type Converter = fn(&Captures<'_>, NaiveDateTime) -> Option<Value>;

struct Extractor {
    kind: TokenKind,
    regex: &'static LazyLock<Regex>,
    convert: Converter,
    /// Im Notiz-/Link-Modus werden nur Tags und Kategorien extrahiert.
    in_note_mode: bool,
}

macro_rules! re {
    ($name:ident, $pattern:expr) => {
        static $name: LazyLock<Regex> =
            LazyLock::new(|| Regex::new($pattern).expect("gültiger Parser-Regex"));
    };
}

re!(
    MODE_PREFIX,
    r"(?i)^\s*(t|todo|task|aufgabe|e|termin|event|cal|n|notiz|note|l|link|url|verweis):\s*"
);
re!(URL_TOKEN, r"(?i)(?:^|\s)((?:https?://)[^\s<>\[\](){}]+)");
re!(QUOTED, r#""[^"]*"|„[^“”]*[“”]"#);
re!(
    ISO_DATE,
    r"(?i)(?:^|\s)((?:am\s+)?([0-9]{4})-([0-9]{2})-([0-9]{2}))"
);
re!(
    DMY_DATE,
    r"(?i)(?:^|\s)((?:am\s+)?([0-9]{1,2})\.([0-9]{1,2})\.([0-9]{4})?)"
);
re!(
    TIME_RANGE,
    r"(?i)(?:^|\s)((?:von\s+)?([0-9]{1,2})(?::([0-9]{2}))?\s*(?:-|–|bis)\s*([0-9]{1,2})(?::([0-9]{2}))?(\s*uhr)?)"
);
re!(
    CLOCK_TIME,
    r"(?i)(?:^|\s)((?:um\s+)?([0-9]{1,2}):([0-9]{2})(?:\s*uhr)?)"
);
re!(HOUR_TIME, r"(?i)(?:^|\s)((?:um\s+)?([0-9]{1,2})\s*uhr)");
re!(
    REC_EVERY_WEEKDAY,
    r"(?i)(?:^|\s)((?:jeden|jede|jedes|every)\s+(?:(?P<nth>[0-9]{1,2})\.?(?:st|nd|rd|th)?\s+)?(?P<day>montag|dienstag|mittwoch|donnerstag|freitag|samstag|sonnabend|sonntag|monday|tuesday|wednesday|thursday|friday|saturday|sunday))"
);
re!(
    REC_EVERY_N,
    r"(?i)(?:^|\s)((?:alle|every)\s+(?P<n>[0-9]{1,3})\s+(?P<unit>stunden|stunde|std|hours|hour|h|tagen|tage|wochen|monaten|monate|jahren|jahre|days|weeks|months|years))"
);
re!(
    REC_KEYWORD,
    r"(?i)(?:^|\s)((?P<word>stündlich|hourly|täglich|daily|werktags|weekdays|wöchentlich|weekly|monatlich|monthly|jährlich|yearly|annually|jede\s+stunde|every\s+hour|jeden\s+werktag|every\s+weekday|jeden\s+tag|every\s+day|jede\s+woche|every\s+week|jeden\s+monat|every\s+month|jedes\s+jahr|every\s+year)(?:\s+am\s+(?P<md>[0-9]{1,2})\.)?)"
);
re!(
    REL_OFFSET,
    r"(?i)(?:^|\s)(in\s+(?P<n>[0-9]{1,3}|einer|einem|eine|ein|an|one)\s*(?P<unit>minuten|minutes|minute|min|stunden|stunde|std|hours|hour|tagen|tage|tag|wochen|woche|weeks|week|monaten|monat|months|month|days|day|h|d)\b)"
);
re!(
    NEXT_WEEK,
    r"(?i)(?:^|\s)((?:nächste|nächster|nächsten|kommende|kommenden|next)\s+(?:woche|week))"
);
re!(
    WEEKDAY_NAMED,
    r"(?i)(?:^|\s)((?:(?P<mod>am|nächsten|nächste|nächster|diesen|kommenden|next|this|on)\s+)?(?P<day>montag|dienstag|mittwoch|donnerstag|freitag|samstag|sonnabend|sonntag|monday|tuesday|wednesday|thursday|friday|saturday|sunday))"
);
re!(
    WEEKDAY_ABBR,
    r"(?i)(?:^|\s)((?P<mod>nächsten|nächste|nächster|diesen|kommenden|next|this)\s+(?P<day>mon|tue|wed|thu|fri|sat|sun|mo|di|mi|do|fr|sa|so)(?:\.|\b))"
);
re!(
    REL_DATE,
    r"(?i)(?:^|\s)(übermorgen|day\s+after\s+tomorrow|heute|today|morgen|tomorrow)"
);
re!(TAG, r"(?:^|\s)(#([\p{L}\p{N}_-]+))");
re!(CATEGORY, r"(?:^|\s)(@([\p{L}\p{N}_-]+))");
re!(
    PRIORITY,
    r"(?i)(?:^|\s)(!(?:!!|!|[1-3]|niedrig|mittel|hoch|low|medium|high))"
);
re!(REMINDER, r"(?i)(?:^|\s)(~([0-9]{1,4})\s*(min|m|std|h|d))");

/// Reihenfolge = Priorität: früher erkannte Spans blockieren überlappende spätere.
#[rustfmt::skip]
static EXTRACTORS: &[Extractor] = &[
    Extractor { kind: TokenKind::Date, regex: &ISO_DATE, convert: datetime_de_en::iso_date, in_note_mode: false },
    Extractor { kind: TokenKind::Date, regex: &DMY_DATE, convert: datetime_de_en::dmy_date, in_note_mode: false },
    Extractor { kind: TokenKind::TimeRange, regex: &TIME_RANGE, convert: datetime_de_en::time_range, in_note_mode: false },
    Extractor { kind: TokenKind::Time, regex: &CLOCK_TIME, convert: datetime_de_en::clock_time, in_note_mode: false },
    Extractor { kind: TokenKind::Time, regex: &HOUR_TIME, convert: datetime_de_en::hour_time, in_note_mode: false },
    Extractor { kind: TokenKind::Recurrence, regex: &REC_EVERY_WEEKDAY, convert: recurrence_parse::every_weekday, in_note_mode: false },
    Extractor { kind: TokenKind::Recurrence, regex: &REC_EVERY_N, convert: recurrence_parse::every_n_units, in_note_mode: false },
    Extractor { kind: TokenKind::Recurrence, regex: &REC_KEYWORD, convert: recurrence_parse::keyword, in_note_mode: false },
    Extractor { kind: TokenKind::Date, regex: &REL_OFFSET, convert: datetime_de_en::relative_offset, in_note_mode: false },
    Extractor { kind: TokenKind::Date, regex: &NEXT_WEEK, convert: datetime_de_en::next_week, in_note_mode: false },
    Extractor { kind: TokenKind::Date, regex: &WEEKDAY_NAMED, convert: datetime_de_en::weekday_date, in_note_mode: false },
    Extractor { kind: TokenKind::Date, regex: &WEEKDAY_ABBR, convert: datetime_de_en::weekday_date, in_note_mode: false },
    Extractor { kind: TokenKind::Date, regex: &REL_DATE, convert: datetime_de_en::relative_date, in_note_mode: false },
    Extractor { kind: TokenKind::Url, regex: &URL_TOKEN, convert: url_token, in_note_mode: true },
    Extractor { kind: TokenKind::Tag, regex: &TAG, convert: tag, in_note_mode: true },
    Extractor { kind: TokenKind::Category, regex: &CATEGORY, convert: category, in_note_mode: true },
    Extractor { kind: TokenKind::Priority, regex: &PRIORITY, convert: priority, in_note_mode: false },
    Extractor { kind: TokenKind::Reminder, regex: &REMINDER, convert: reminder, in_note_mode: false },
];

fn url_token(c: &Captures<'_>, _: NaiveDateTime) -> Option<Value> {
    let mut url = c[1]
        .trim_end_matches(['.', ',', ';', ':', ')', ']'])
        .to_string();
    if !(url.starts_with("http://")
        || url.starts_with("https://")
        || url.starts_with("HTTP://")
        || url.starts_with("HTTPS://"))
    {
        return None;
    }
    // Trailing Satzzeichen am Host-Pfad entfernen
    while url.ends_with(['.', ',', ';', ')', ']']) {
        url.pop();
    }
    (!url.is_empty()).then_some(Value::Url(url))
}

fn tag(c: &Captures<'_>, _: NaiveDateTime) -> Option<Value> {
    Some(Value::Tag(c[2].to_lowercase()))
}

fn category(c: &Captures<'_>, _: NaiveDateTime) -> Option<Value> {
    Some(Value::Category(c[2].to_lowercase()))
}

fn priority(c: &Captures<'_>, _: NaiveDateTime) -> Option<Value> {
    let p = match c[1].to_lowercase().as_str() {
        "!1" | "!niedrig" | "!low" => 1,
        "!2" | "!mittel" | "!medium" | "!!" => 2,
        "!3" | "!hoch" | "!high" | "!!!" => 3,
        _ => return None,
    };
    Some(Value::Priority(p))
}

fn reminder(c: &Captures<'_>, _: NaiveDateTime) -> Option<Value> {
    let amount: u32 = c[2].parse().ok()?;
    let factor = match c[3].to_lowercase().as_str() {
        "m" | "min" => 1,
        "h" | "std" => 60,
        "d" => 1440,
        _ => return None,
    };
    (amount > 0).then(|| Value::Reminder(amount * factor))
}

fn overlaps(a: (usize, usize), b: (usize, usize)) -> bool {
    a.0 < b.1 && b.0 < a.1
}

/// Ein Token muss an Wortgrenze enden, damit z. B. `#tag` in `#tag!x` oder
/// `~30mx` nicht teilweise konsumiert wird.
fn ends_at_boundary(raw: &str, end: usize) -> bool {
    raw[end..]
        .chars()
        .next()
        .is_none_or(|c| c.is_whitespace() || matches!(c, ',' | ';' | ')'))
}

fn utf16_offset(raw: &str, byte_idx: usize) -> u32 {
    u32::try_from(raw[..byte_idx].encode_utf16().count()).unwrap_or(u32::MAX)
}

fn build_title(raw: &str, spans: &[Span], quotes: &[(usize, usize)]) -> String {
    let mut out = String::with_capacity(raw.len());
    for (idx, ch) in raw.char_indices() {
        let inside_span = spans.iter().any(|s| idx >= s.start && idx < s.end);
        let is_quote_mark = quotes
            .iter()
            .any(|&(qs, qe)| idx == qs || idx + ch.len_utf8() == qe);
        if !inside_span && !is_quote_mark {
            out.push(ch);
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn is_dismissed(dismissed: &[DismissedToken], kind: TokenKind, text: &str) -> bool {
    let text = text.trim().to_lowercase();
    dismissed
        .iter()
        .any(|d| d.kind == kind && d.text.trim().to_lowercase() == text)
}

/// Implizite Typ-Ableitung ohne Präfix/Override.
fn infer_item_type(spans: &[Span]) -> ItemType {
    let mut has_range = false;
    let mut has_action = false;
    let mut has_url = false;
    for span in spans {
        match &span.value {
            Value::Range(..) => has_range = true,
            Value::Url(_) => has_url = true,
            Value::Date(_)
            | Value::WeekdayDate { .. }
            | Value::Instant(_)
            | Value::Time(_)
            | Value::Priority(_)
            | Value::Reminder(_)
            | Value::Recurrence(_) => has_action = true,
            Value::Mode(_) | Value::Tag(_) | Value::Category(_) => {}
        }
    }
    if has_url && !has_range && !has_action {
        ItemType::Link
    } else if has_range {
        ItemType::Event
    } else if has_action {
        ItemType::Task
    } else {
        // Freitext ohne Datums-/Aktionsmarker (nur optional Tags/@) → Notiz.
        ItemType::Note
    }
}

/// Parst die Rohzeile relativ zum lokalen Zeitpunkt `now`.
pub fn parse(raw: &str, now: NaiveDateTime) -> ParsedCapturePreview {
    parse_with(raw, now, &[], None)
}

/// Wie [`parse`], ignoriert aber die in `dismissed` abgewählten Chips.
/// `type_override` erzwingt den Elementtyp (UI-Typ-Schalter) und steuert den Notiz-Modus.
pub fn parse_with(
    raw: &str,
    now: NaiveDateTime,
    dismissed: &[DismissedToken],
    type_override: Option<ItemType>,
) -> ParsedCapturePreview {
    let mut spans: Vec<Span> = Vec::new();

    let mut mode: Option<ItemType> = None;
    if let Some(c) = MODE_PREFIX.captures(raw) {
        let whole = c.get(0).expect("Gesamtmatch");
        if !is_dismissed(dismissed, TokenKind::ModePrefix, whole.as_str()) {
            let item_type = match c[1].to_lowercase().as_str() {
                "t" | "todo" | "task" | "aufgabe" => ItemType::Task,
                "e" | "termin" | "event" | "cal" => ItemType::Event,
                "l" | "link" | "url" | "verweis" => ItemType::Link,
                _ => ItemType::Note,
            };
            mode = Some(item_type);
            spans.push(Span {
                start: whole.start(),
                end: whole.end(),
                kind: TokenKind::ModePrefix,
                value: Value::Mode(item_type),
            });
        }
    }

    let quotes: Vec<(usize, usize)> = QUOTED
        .find_iter(raw)
        .map(|m| (m.start(), m.end()))
        .collect();
    // Override schlägt Präfix: der UI-Schalter steuert Extraktion (Notiz/Link = nur Tags/@/URL).
    let effective_mode = type_override.or(mode);
    let note_mode = matches!(effective_mode, Some(ItemType::Note) | Some(ItemType::Link));

    for ex in EXTRACTORS {
        if note_mode && !ex.in_note_mode {
            continue;
        }
        for c in ex.regex.captures_iter(raw) {
            let token = c.get(1).expect("Gruppe 1 ist das Token");
            let range = (token.start(), token.end());
            if quotes.iter().any(|&q| overlaps(q, range))
                || spans.iter().any(|s| overlaps((s.start, s.end), range))
                || !ends_at_boundary(raw, range.1)
                || is_dismissed(dismissed, ex.kind, token.as_str())
            {
                continue;
            }
            let Some(value) = (ex.convert)(&c, now) else {
                continue;
            };
            let wanted = slots(&value);
            if wanted != 0 && spans.iter().any(|s| slots(&s.value) & wanted != 0) {
                continue;
            }
            spans.push(Span {
                start: range.0,
                end: range.1,
                kind: ex.kind,
                value,
            });
        }
    }
    spans.sort_by_key(|s| s.start);

    // Leerer-Titel-Schutz: notfalls zuletzt erkannte Metadaten wieder als Titeltext behandeln.
    // URL-Spans bleiben erhalten (Titel kommt später aus der URL-Heuristik).
    let mut title = build_title(raw, &spans, &quotes);
    while title.is_empty() {
        let Some(pos) = spans
            .iter()
            .rposition(|s| s.kind != TokenKind::ModePrefix && s.kind != TokenKind::Url)
        else {
            break;
        };
        spans.remove(pos);
        title = build_title(raw, &spans, &quotes);
    }

    // Ohne Präfix/Override: Zeitspanne → Termin; reine Freitextzeile ohne
    // Datums-/Aktionsmarker → Notiz; sonst Aufgabe (Architektur + Bugfix).
    let inferred = infer_item_type(&spans);
    let mut preview = ParsedCapturePreview {
        item_type: effective_mode.unwrap_or(inferred),
        explicit_type: effective_mode.is_some(),
        title,
        task_note: None,
        tags: Vec::new(),
        category: None,
        priority: None,
        reminder_minutes_before: None,
        date: None,
        start_time: None,
        end_time: None,
        recurrence: None,
        url: None,
        tokens: Vec::with_capacity(spans.len()),
    };
    if preview.item_type == ItemType::Task {
        let (task_title, note) = split_task_note(&preview.title);
        preview.title = task_title;
        preview.task_note = note;
    }

    let mut date: Option<NaiveDate> = None;
    let mut roll_weekday = false;
    let mut start: Option<NaiveTime> = None;
    for span in &spans {
        match &span.value {
            Value::Mode(_) => {}
            Value::Url(u) => {
                if preview.url.is_none() {
                    preview.url = Some(u.clone());
                }
            }
            Value::Tag(t) => {
                if !preview.tags.contains(t) {
                    preview.tags.push(t.clone());
                }
            }
            Value::Category(c) => preview.category = Some(c.clone()),
            Value::Priority(p) => preview.priority = Some(*p),
            Value::Reminder(m) => preview.reminder_minutes_before = Some(*m),
            Value::Date(d) => date = Some(*d),
            Value::WeekdayDate {
                date: d,
                roll_if_past,
            } => {
                date = Some(*d);
                roll_weekday = *roll_if_past;
            }
            Value::Instant(at) => {
                date = Some(at.date());
                start = Some(at.time());
            }
            Value::Time(t) => start = Some(*t),
            Value::Range(a, b) => {
                start = Some(*a);
                preview.end_time = Some(b.format("%H:%M").to_string());
            }
            Value::Recurrence(r) => preview.recurrence = Some(r.clone()),
        }
        preview.tokens.push(ParsedToken {
            kind: span.kind,
            start: utf16_offset(raw, span.start),
            end: utf16_offset(raw, span.end),
            text: raw[span.start..span.end].trim().to_string(),
        });
    }

    let today = now.date();
    let time_passed = start.is_some_and(|t| t <= now.time());
    if let (Some(d), true) = (date, roll_weekday && time_passed) {
        date = d.checked_add_days(Days::new(7));
    }
    if date.is_none() {
        if let Some(rule) = &preview.recurrence {
            let first = task_recurrence::first_on_or_after(rule, today);
            date = Some(if first == today && time_passed {
                task_recurrence::next_after(rule, today).unwrap_or(first)
            } else {
                first
            });
        } else if start.is_some() && !note_mode {
            date = Some(if time_passed {
                today.checked_add_days(Days::new(1)).unwrap_or(today)
            } else {
                today
            });
        }
    }
    preview.date = date.map(|d| d.format("%Y-%m-%d").to_string());
    preview.start_time = start.map(|t| t.format("%H:%M").to_string());
    preview
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Dienstag, 1. Dezember 2026, 10:00 Uhr.
    fn now() -> NaiveDateTime {
        NaiveDate::from_ymd_opt(2026, 12, 1)
            .unwrap()
            .and_hms_opt(10, 0, 0)
            .unwrap()
    }

    fn p(raw: &str) -> ParsedCapturePreview {
        parse(raw, now())
    }

    #[test]
    fn plain_freitext_defaults_to_note() {
        let r = p("Internetrechnung bezahlen");
        assert_eq!(r.item_type, ItemType::Note);
        assert!(!r.explicit_type);
        assert_eq!(r.title, "Internetrechnung bezahlen");
        assert_eq!(r.date, None);
        assert_eq!(r.start_time, None);
        assert!(r.tokens.is_empty());
    }

    #[test]
    fn user_bug_rammstein_zwitter_is_note_by_default() {
        let r = p("Rammstein Zwitter hat kein Video");
        assert_eq!(r.item_type, ItemType::Note);
        assert!(!r.explicit_type);
        assert_eq!(r.title, "Rammstein Zwitter hat kein Video");
        assert!(r.tokens.is_empty());
    }

    #[test]
    fn type_override_forces_task_or_note() {
        let raw = "Rammstein Zwitter hat kein Video";
        let as_task = parse_with(raw, now(), &[], Some(ItemType::Task));
        assert_eq!(as_task.item_type, ItemType::Task);
        assert!(as_task.explicit_type);
        assert_eq!(as_task.title, raw);

        let as_note = parse_with(raw, now(), &[], Some(ItemType::Note));
        assert_eq!(as_note.item_type, ItemType::Note);
        assert!(as_note.explicit_type);

        let with_date = parse_with("Arzt morgen 14:00", now(), &[], Some(ItemType::Note));
        assert_eq!(with_date.item_type, ItemType::Note);
        assert_eq!(
            with_date.title, "Arzt morgen 14:00",
            "Notiz-Override behält Datum/Zeit im Titel"
        );
        assert_eq!(with_date.date, None);
        assert_eq!(with_date.start_time, None);
    }

    #[test]
    fn spec_tomorrow_with_time() {
        let r = p("Morgen 14:30 Arzttermin");
        assert_eq!(r.item_type, ItemType::Task);
        assert_eq!(r.title, "Arzttermin");
        assert_eq!(r.date.as_deref(), Some("2026-12-02"));
        assert_eq!(r.start_time.as_deref(), Some("14:30"));
    }

    #[test]
    fn spec_weekday_with_hour() {
        let r = p("Freitag 10 Uhr Telefonat");
        assert_eq!(r.title, "Telefonat");
        assert_eq!(r.date.as_deref(), Some("2026-12-04"));
        assert_eq!(r.start_time.as_deref(), Some("10:00"));
    }

    #[test]
    fn spec_every_monday() {
        let r = p("Jeden Montag 8 Uhr Wochenplanung");
        assert_eq!(r.title, "Wochenplanung");
        assert_eq!(r.date.as_deref(), Some("2026-12-07"));
        assert_eq!(r.start_time.as_deref(), Some("08:00"));
        let rule = r.recurrence.expect("Wiederholung");
        assert_eq!(rule.frequency, task_recurrence::RecurrenceFrequency::Weekly);
        assert_eq!(rule.interval, 1);
        assert_eq!(rule.by_weekday, vec!["MO"]);
        assert!(r.tokens.iter().any(|t| t.kind == TokenKind::Recurrence));
    }

    #[test]
    fn spec_in_thirty_minutes() {
        let r = p("In 30 Minuten E-Mails überprüfen");
        assert_eq!(r.title, "E-Mails überprüfen");
        assert_eq!(r.date.as_deref(), Some("2026-12-01"));
        assert_eq!(r.start_time.as_deref(), Some("10:30"));
    }

    #[test]
    fn spec_note_prefix() {
        let r = p("Notiz: Idee für ein neues Musikvideo");
        assert_eq!(r.item_type, ItemType::Note);
        assert!(r.explicit_type);
        assert_eq!(r.title, "Idee für ein neues Musikvideo");
        assert_eq!(r.date, None);
    }

    #[test]
    fn url_implies_link_and_prefix_works() {
        let r = p("https://open.spotify.com/track/abc Song XY #musik");
        assert_eq!(r.item_type, ItemType::Link);
        assert_eq!(r.url.as_deref(), Some("https://open.spotify.com/track/abc"));
        assert_eq!(r.title, "Song XY");
        assert_eq!(r.tags, vec!["musik"]);
        assert!(r.tokens.iter().any(|t| t.kind == TokenKind::Url));

        let prefixed = p("link: https://example.com/page Lesenswert");
        assert_eq!(prefixed.item_type, ItemType::Link);
        assert!(prefixed.explicit_type);
        assert_eq!(prefixed.url.as_deref(), Some("https://example.com/page"));
        assert_eq!(prefixed.title, "Lesenswert");
    }

    #[test]
    fn spec_task_prefix_with_tag_and_priority() {
        let r = p("Aufgabe: Softwareprojekt weiterentwickeln #Projekt !hoch");
        assert_eq!(r.item_type, ItemType::Task);
        assert!(r.explicit_type);
        assert_eq!(r.title, "Softwareprojekt weiterentwickeln");
        assert_eq!(r.tags, vec!["projekt"]);
        assert_eq!(r.priority, Some(3));
    }

    #[test]
    fn event_prefix_german_word() {
        let r = p("Termin: Zahnarzt 09:30-10:15");
        assert_eq!(r.item_type, ItemType::Event);
        assert_eq!(r.end_time.as_deref(), Some("10:15"));
    }

    #[test]
    fn full_task_example_from_architecture() {
        let r = p("Steuerunterlagen sortieren morgen 17:00 !hoch @finanzen #steuer ~30m");
        assert_eq!(r.item_type, ItemType::Task);
        assert_eq!(r.title, "Steuerunterlagen sortieren");
        assert_eq!(r.date.as_deref(), Some("2026-12-02"));
        assert_eq!(r.start_time.as_deref(), Some("17:00"));
        assert_eq!(r.priority, Some(3));
        assert_eq!(r.category.as_deref(), Some("finanzen"));
        assert_eq!(r.tags, vec!["steuer"]);
        assert_eq!(r.reminder_minutes_before, Some(30));
    }

    #[test]
    fn task_note_separator_creates_note_payload() {
        let r = p("Aufgabe: Budget prüfen // Zahlen aus Q4 gegenprüfen");
        assert_eq!(r.item_type, ItemType::Task);
        assert_eq!(r.title, "Budget prüfen");
        assert_eq!(r.task_note.as_deref(), Some("Zahlen aus Q4 gegenprüfen"));
    }

    #[test]
    fn event_prefix_with_range_and_dmy_date() {
        let r = p("e: Zahnarzt Dr. Weber 18.05. 09:30-10:15 @privat ~1h");
        assert_eq!(r.item_type, ItemType::Event);
        assert!(r.explicit_type);
        assert_eq!(r.title, "Zahnarzt Dr. Weber");
        assert_eq!(
            r.date.as_deref(),
            Some("2027-05-18"),
            "vergangenes Datum ohne Jahr → nächstes Jahr"
        );
        assert_eq!(r.start_time.as_deref(), Some("09:30"));
        assert_eq!(r.end_time.as_deref(), Some("10:15"));
        assert_eq!(r.reminder_minutes_before, Some(60));
    }

    #[test]
    fn time_range_without_prefix_implies_event() {
        let r = p("Teammeeting 14-15:30 Uhr");
        assert_eq!(r.item_type, ItemType::Event);
        assert_eq!(r.title, "Teammeeting");
        assert_eq!(r.end_time.as_deref(), Some("15:30"));
        assert_eq!(r.date.as_deref(), Some("2026-12-01"));
    }

    #[test]
    fn plain_number_ranges_are_not_times() {
        let r = p("Kapitel 3-4 lesen");
        assert_eq!(r.item_type, ItemType::Note);
        assert_eq!(r.title, "Kapitel 3-4 lesen");
        assert!(r.tokens.is_empty());
    }

    #[test]
    fn note_mode_keeps_dates_in_title() {
        let r = p("n: Geschenkideen für Anna morgen !hoch #familie");
        assert_eq!(r.item_type, ItemType::Note);
        assert_eq!(r.title, "Geschenkideen für Anna morgen !hoch");
        assert_eq!(r.tags, vec!["familie"]);
        assert_eq!(r.date, None);
        assert_eq!(r.priority, None);
    }

    #[test]
    fn quoted_text_is_protected() {
        let r = p("Buch \"Meeting morgen 10:00\" lesen #lesen");
        assert_eq!(r.title, "Buch Meeting morgen 10:00 lesen");
        assert_eq!(r.date, None);
        assert_eq!(r.start_time, None);
        assert_eq!(r.tags, vec!["lesen"]);
    }

    #[test]
    fn empty_title_guard_keeps_last_token_as_title() {
        let r = p("morgen");
        assert_eq!(r.title, "morgen");
        assert_eq!(r.date, None);

        let r = p("#einkauf heute");
        assert_eq!(r.title, "heute");
        assert_eq!(r.tags, vec!["einkauf"]);
    }

    #[test]
    fn iso_date_hour_time_and_english_keywords() {
        let r = p("Call Anna 2027-01-15 um 9 Uhr !!");
        assert_eq!(r.date.as_deref(), Some("2027-01-15"));
        assert_eq!(r.start_time.as_deref(), Some("09:00"));
        assert_eq!(r.priority, Some(2));
        assert_eq!(r.title, "Call Anna");

        let r = p("Pay rent tomorrow !high ~2d");
        assert_eq!(r.date.as_deref(), Some("2026-12-02"));
        assert_eq!(r.priority, Some(3));
        assert_eq!(r.reminder_minutes_before, Some(2880));
        assert_eq!(r.title, "Pay rent");
    }

    #[test]
    fn invalid_dates_and_times_stay_in_title() {
        let r = p("Prüfen 31.02. 25:00");
        assert_eq!(r.date, None);
        assert_eq!(r.start_time, None);
        assert_eq!(r.title, "Prüfen 31.02. 25:00");
    }

    #[test]
    fn tokens_report_utf16_offsets() {
        let raw = "🎉 Party #fest";
        let r = p(raw);
        let tag = r.tokens.iter().find(|t| t.kind == TokenKind::Tag).unwrap();
        let utf16: Vec<u16> = raw.encode_utf16().collect();
        let slice = String::from_utf16(&utf16[tag.start as usize..tag.end as usize]).unwrap();
        assert_eq!(slice, "#fest");
    }

    #[test]
    fn last_category_wins_and_tags_are_deduplicated() {
        let r = p("Plan @arbeit @privat #a #A #b");
        assert_eq!(r.category.as_deref(), Some("privat"));
        assert_eq!(r.tags, vec!["a", "b"]);
        assert_eq!(r.title, "Plan");
    }

    #[test]
    fn weekdays_and_modifiers() {
        // Heute ist Dienstag.
        assert_eq!(p("Sport Donnerstag").date.as_deref(), Some("2026-12-03"));
        assert_eq!(p("Sport am Montag").date.as_deref(), Some("2026-12-07"));
        assert_eq!(
            p("Sport nächsten Dienstag").date.as_deref(),
            Some("2026-12-08")
        );
        assert_eq!(p("Sport next fri").date.as_deref(), Some("2026-12-04"));
        assert_eq!(p("Sport on Sunday").date.as_deref(), Some("2026-12-06"));
        assert_eq!(p("Sport Dienstag").date.as_deref(), Some("2026-12-01"));
        assert_eq!(
            p("Sport Dienstag 9 Uhr").date.as_deref(),
            Some("2026-12-08"),
            "Uhrzeit heute schon vorbei → nächste Woche"
        );
        assert_eq!(
            p("Sport Dienstag 18 Uhr").date.as_deref(),
            Some("2026-12-01")
        );
        assert_eq!(
            p("Planung nächste Woche").date.as_deref(),
            Some("2026-12-07")
        );
        assert_eq!(p("Planung übermorgen").date.as_deref(), Some("2026-12-03"));
    }

    #[test]
    fn short_weekday_names_need_a_modifier() {
        let r = p("Wir sind so müde");
        assert_eq!(r.date, None);
        assert_eq!(r.title, "Wir sind so müde");
        assert_eq!(p("Termin next sa").date.as_deref(), Some("2026-12-05"));
    }

    #[test]
    fn relative_offsets() {
        let r = p("Wäsche in 2 Stunden");
        assert_eq!(r.start_time.as_deref(), Some("12:00"));
        assert_eq!(r.title, "Wäsche");
        let r = p("Report in 3 Tagen");
        assert_eq!(r.date.as_deref(), Some("2026-12-04"));
        assert_eq!(r.start_time, None);
        let r = p("Check in einer Woche");
        assert_eq!(r.date.as_deref(), Some("2026-12-08"));
        let r = p("Ping in 15 minutes");
        assert_eq!(r.start_time.as_deref(), Some("10:15"));
        let r = p("Verlängern in 1 Monat");
        assert_eq!(r.date.as_deref(), Some("2027-01-01"));
        let r = p("Mittagessen in Berlin");
        assert_eq!(r.date, None, "„in“ ohne Zahl ist keine Zeitangabe");
    }

    #[test]
    fn time_without_date_picks_today_or_tomorrow() {
        assert_eq!(p("Anruf 14:30").date.as_deref(), Some("2026-12-01"));
        assert_eq!(p("Anruf 9:00").date.as_deref(), Some("2026-12-02"));
    }

    #[test]
    fn recurrence_variants() {
        use crate::core::task_recurrence::RecurrenceFrequency as F;
        let rule = |raw: &str| p(raw).recurrence.expect(raw);
        assert_eq!(rule("Vitamine täglich").frequency, F::Daily);
        assert_eq!(rule("Backup weekly").frequency, F::Weekly);
        assert_eq!(rule("Miete monatlich am 3.").by_monthday, Some(3));
        assert_eq!(rule("Versicherung jährlich").frequency, F::Yearly);
        assert_eq!(rule("Check stündlich").frequency, F::Hourly);
        assert_eq!(rule("Ping hourly").frequency, F::Hourly);
        assert_eq!(
            rule("Standup werktags 9:30").by_weekday,
            vec!["MO", "TU", "WE", "TH", "FR"]
        );
        let biweekly = rule("Müll jeden 2. Mittwoch");
        assert_eq!(
            (biweekly.interval, biweekly.by_weekday),
            (2, vec!["WE".to_string()])
        );
        let every_n = rule("Gießen alle 3 Tage");
        assert_eq!((every_n.frequency, every_n.interval), (F::Daily, 3));
        let every_hours = rule("Status alle 2 Stunden");
        assert_eq!(
            (every_hours.frequency, every_hours.interval),
            (F::Hourly, 2)
        );
        assert_eq!(rule("Team sync every friday").by_weekday, vec!["FR"]);

        let r = p("Wochenrückblick schreiben jeden Freitag um 16 Uhr @arbeit");
        assert_eq!(r.title, "Wochenrückblick schreiben");
        assert_eq!(r.date.as_deref(), Some("2026-12-04"));
        assert_eq!(r.start_time.as_deref(), Some("16:00"));
        assert_eq!(r.category.as_deref(), Some("arbeit"));

        let r = p("Vitamine täglich 9 Uhr");
        assert_eq!(
            r.date.as_deref(),
            Some("2026-12-02"),
            "9 Uhr ist heute vorbei"
        );
        let r = p("Miete monatlich am 3.");
        assert_eq!(r.date.as_deref(), Some("2026-12-03"));
    }

    #[test]
    fn dismissed_tokens_stay_in_title() {
        let dismissed = [DismissedToken {
            kind: TokenKind::Date,
            text: "Morgen".into(),
        }];
        let r = parse_with("Morgen 14:30 Arzttermin", now(), &dismissed, None);
        assert_eq!(r.title, "Morgen Arzttermin");
        assert_eq!(r.start_time.as_deref(), Some("14:30"));
        assert_eq!(r.date.as_deref(), Some("2026-12-01"));

        let prefix = [DismissedToken {
            kind: TokenKind::ModePrefix,
            text: "Notiz:".into(),
        }];
        let r = parse_with("Notiz: Idee", now(), &prefix, None);
        assert_eq!(r.item_type, ItemType::Note);
        assert_eq!(r.title, "Notiz: Idee");
    }

    #[test]
    fn parser_corpus_is_stable() {
        let cases: &[(&str, &str, Option<&str>, Option<&str>)] = &[
            (
                "Zahnarzt heute 15:00",
                "Zahnarzt",
                Some("2026-12-01"),
                Some("15:00"),
            ),
            ("Today 17:30 gym", "gym", Some("2026-12-01"), Some("17:30")),
            ("Tomorrow call mom", "call mom", Some("2026-12-02"), None),
            ("Geburtstag 24.12.", "Geburtstag", Some("2026-12-24"), None),
            (
                "Silvester 31.12.2026 20 Uhr",
                "Silvester",
                Some("2026-12-31"),
                Some("20:00"),
            ),
            (
                "Einkaufen um 18:15 Uhr",
                "Einkaufen",
                Some("2026-12-01"),
                Some("18:15"),
            ),
            ("Bericht am 2027-02-01", "Bericht", Some("2027-02-01"), None),
            ("Abgabe Freitag", "Abgabe", Some("2026-12-04"), None),
            (
                "Lunch with Sam Wednesday 12:30",
                "Lunch with Sam",
                Some("2026-12-02"),
                Some("12:30"),
            ),
            ("Plan überdenken", "Plan überdenken", None, None),
        ];
        for (raw, title, date, time) in cases {
            let r = p(raw);
            assert_eq!(&r.title, title, "{raw}");
            assert_eq!(r.date.as_deref(), *date, "{raw}");
            assert_eq!(r.start_time.as_deref(), *time, "{raw}");
        }
    }
}
