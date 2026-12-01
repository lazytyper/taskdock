//! Lokaler, deterministischer Quick-Capture-Parser (Deutsch/Englisch).
//!
//! Ausbaustufe 1 erkennt: Modus-Präfix, geschützte Bereiche in Anführungszeichen,
//! `#tags`, `@kategorie`, Priorität, `~erinnerung`, absolute und einfache relative
//! Daten, Uhrzeiten und Zeitspannen. Wochentage, `in N Tagen` und Wiederholungen
//! folgen in einer späteren Ausbaustufe.

mod datetime_de_en;

use std::sync::LazyLock;

use chrono::{NaiveDate, NaiveTime};
use regex::{Captures, Regex};
use serde::{Deserialize, Serialize};
use specta::Type;

use crate::core::models::ItemType;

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
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct ParsedToken {
    pub kind: TokenKind,
    /// Start/Ende als UTF-16-Offsets (passend zu JavaScript-String-Indizes).
    pub start: u32,
    pub end: u32,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct ParsedCapturePreview {
    pub item_type: ItemType,
    pub explicit_type: bool,
    pub title: String,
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
    pub tokens: Vec<ParsedToken>,
}

#[derive(Debug, Clone, PartialEq)]
enum Value {
    Mode(ItemType),
    Tag(String),
    Category(String),
    Priority(u8),
    Reminder(u32),
    Date(NaiveDate),
    Time(NaiveTime),
    Range(NaiveTime, NaiveTime),
}

#[derive(Debug, Clone)]
struct Span {
    start: usize,
    end: usize,
    kind: TokenKind,
    value: Value,
}

type Converter = fn(&Captures<'_>, NaiveDate) -> Option<Value>;

struct Extractor {
    kind: TokenKind,
    regex: &'static LazyLock<Regex>,
    convert: Converter,
    /// Im Notiz-Modus werden nur Tags und Kategorien extrahiert.
    in_note_mode: bool,
    single: bool,
}

macro_rules! re {
    ($name:ident, $pattern:expr) => {
        static $name: LazyLock<Regex> =
            LazyLock::new(|| Regex::new($pattern).expect("gültiger Parser-Regex"));
    };
}

re!(
    MODE_PREFIX,
    r"(?i)^\s*(t|todo|e|termin|cal|n|notiz|note):\s*"
);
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
    REL_DATE,
    r"(?i)(?:^|\s)(übermorgen|heute|today|morgen|tomorrow)"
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
    Extractor { kind: TokenKind::Date, regex: &ISO_DATE, convert: datetime_de_en::iso_date, in_note_mode: false, single: true },
    Extractor { kind: TokenKind::Date, regex: &DMY_DATE, convert: datetime_de_en::dmy_date, in_note_mode: false, single: true },
    Extractor { kind: TokenKind::TimeRange, regex: &TIME_RANGE, convert: datetime_de_en::time_range, in_note_mode: false, single: true },
    Extractor { kind: TokenKind::Time, regex: &CLOCK_TIME, convert: datetime_de_en::clock_time, in_note_mode: false, single: true },
    Extractor { kind: TokenKind::Time, regex: &HOUR_TIME, convert: datetime_de_en::hour_time, in_note_mode: false, single: true },
    Extractor { kind: TokenKind::Date, regex: &REL_DATE, convert: datetime_de_en::relative_date, in_note_mode: false, single: true },
    Extractor { kind: TokenKind::Tag, regex: &TAG, convert: tag, in_note_mode: true, single: false },
    Extractor { kind: TokenKind::Category, regex: &CATEGORY, convert: category, in_note_mode: true, single: false },
    Extractor { kind: TokenKind::Priority, regex: &PRIORITY, convert: priority, in_note_mode: false, single: true },
    Extractor { kind: TokenKind::Reminder, regex: &REMINDER, convert: reminder, in_note_mode: false, single: true },
];

fn tag(c: &Captures<'_>, _: NaiveDate) -> Option<Value> {
    Some(Value::Tag(c[2].to_lowercase()))
}

fn category(c: &Captures<'_>, _: NaiveDate) -> Option<Value> {
    Some(Value::Category(c[2].to_lowercase()))
}

fn priority(c: &Captures<'_>, _: NaiveDate) -> Option<Value> {
    let p = match c[1].to_lowercase().as_str() {
        "!1" | "!niedrig" | "!low" => 1,
        "!2" | "!mittel" | "!medium" | "!!" => 2,
        "!3" | "!hoch" | "!high" | "!!!" => 3,
        _ => return None,
    };
    Some(Value::Priority(p))
}

fn reminder(c: &Captures<'_>, _: NaiveDate) -> Option<Value> {
    let amount: u32 = c[2].parse().ok()?;
    let factor = match c[3].to_lowercase().as_str() {
        "m" | "min" => 1,
        "h" | "std" => 60,
        "d" => 1440,
        _ => return None,
    };
    (amount > 0).then(|| Value::Reminder(amount * factor))
}

/// Uhrzeit und Zeitspanne belegen denselben Slot (`start_time`).
fn same_slot(a: TokenKind, b: TokenKind) -> bool {
    let slot = |k| match k {
        TokenKind::TimeRange => TokenKind::Time,
        other => other,
    };
    slot(a) == slot(b)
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

/// Parst die Rohzeile relativ zum lokalen Kalendertag `today`.
pub fn parse(raw: &str, today: NaiveDate) -> ParsedCapturePreview {
    let mut spans: Vec<Span> = Vec::new();

    let mut mode: Option<ItemType> = None;
    if let Some(c) = MODE_PREFIX.captures(raw) {
        let whole = c.get(0).expect("Gesamtmatch");
        let item_type = match c[1].to_lowercase().as_str() {
            "t" | "todo" => ItemType::Task,
            "e" | "termin" | "cal" => ItemType::Event,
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

    let quotes: Vec<(usize, usize)> = QUOTED
        .find_iter(raw)
        .map(|m| (m.start(), m.end()))
        .collect();
    let note_mode = mode == Some(ItemType::Note);

    for ex in EXTRACTORS {
        if note_mode && !ex.in_note_mode {
            continue;
        }
        for c in ex.regex.captures_iter(raw) {
            let token = c.get(1).expect("Gruppe 1 ist das Token");
            let range = (token.start(), token.end());
            if ex.single && spans.iter().any(|s| same_slot(s.kind, ex.kind)) {
                break;
            }
            if quotes.iter().any(|&q| overlaps(q, range))
                || spans.iter().any(|s| overlaps((s.start, s.end), range))
                || !ends_at_boundary(raw, range.1)
            {
                continue;
            }
            if let Some(value) = (ex.convert)(&c, today) {
                spans.push(Span {
                    start: range.0,
                    end: range.1,
                    kind: ex.kind,
                    value,
                });
            }
        }
    }
    spans.sort_by_key(|s| s.start);

    // Leerer-Titel-Schutz: notfalls zuletzt erkannte Metadaten wieder als Titeltext behandeln.
    let mut title = build_title(raw, &spans, &quotes);
    while title.is_empty() {
        let Some(pos) = spans.iter().rposition(|s| s.kind != TokenKind::ModePrefix) else {
            break;
        };
        spans.remove(pos);
        title = build_title(raw, &spans, &quotes);
    }

    let mut preview = ParsedCapturePreview {
        item_type: mode.unwrap_or(ItemType::Task),
        explicit_type: mode.is_some(),
        title,
        tags: Vec::new(),
        category: None,
        priority: None,
        reminder_minutes_before: None,
        date: None,
        start_time: None,
        end_time: None,
        tokens: Vec::with_capacity(spans.len()),
    };
    for span in &spans {
        match &span.value {
            Value::Mode(_) => {}
            Value::Tag(t) => {
                if !preview.tags.contains(t) {
                    preview.tags.push(t.clone());
                }
            }
            Value::Category(c) => preview.category = Some(c.clone()),
            Value::Priority(p) => preview.priority = Some(*p),
            Value::Reminder(m) => preview.reminder_minutes_before = Some(*m),
            Value::Date(d) => preview.date = Some(d.format("%Y-%m-%d").to_string()),
            Value::Time(t) => preview.start_time = Some(t.format("%H:%M").to_string()),
            Value::Range(a, b) => {
                preview.start_time = Some(a.format("%H:%M").to_string());
                preview.end_time = Some(b.format("%H:%M").to_string());
                if mode.is_none() {
                    preview.item_type = ItemType::Event;
                }
            }
        }
        preview.tokens.push(ParsedToken {
            kind: span.kind,
            start: utf16_offset(raw, span.start),
            end: utf16_offset(raw, span.end),
            text: raw[span.start..span.end].trim().to_string(),
        });
    }
    preview
}

#[cfg(test)]
mod tests {
    use super::*;

    fn today() -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, 1).unwrap()
    }

    fn p(raw: &str) -> ParsedCapturePreview {
        parse(raw, today())
    }

    #[test]
    fn full_task_example_from_spec() {
        let r = p("Steuerunterlagen sortieren morgen 17:00 !hoch @finanzen #steuer ~30m");
        assert_eq!(r.item_type, ItemType::Task);
        assert!(!r.explicit_type);
        assert_eq!(r.title, "Steuerunterlagen sortieren");
        assert_eq!(r.date.as_deref(), Some("2026-12-02"));
        assert_eq!(r.start_time.as_deref(), Some("17:00"));
        assert_eq!(r.priority, Some(3));
        assert_eq!(r.category.as_deref(), Some("finanzen"));
        assert_eq!(r.tags, vec!["steuer"]);
        assert_eq!(r.reminder_minutes_before, Some(30));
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
    }

    #[test]
    fn plain_number_ranges_are_not_times() {
        let r = p("Kapitel 3-4 lesen");
        assert_eq!(r.item_type, ItemType::Task);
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
}
