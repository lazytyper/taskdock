-- Erweitert recurrence_rules.frequency um 'hourly' (RFC-5545 FREQ=HOURLY).
-- SQLite kann CHECK-Constraints nicht per ALTER erweitern → Tabelle neu aufbauen.
-- Trigger, die auf recurrence_rules zeigen, müssen währenddessen weg und zurück.

PRAGMA foreign_keys = OFF;

DROP TRIGGER IF EXISTS trg_events_cleanup_rule;

CREATE TABLE recurrence_rules__new (
    id               TEXT    PRIMARY KEY CHECK (length(id) = 36),
    rrule_text       TEXT    NOT NULL,
    frequency        TEXT    NOT NULL CHECK (frequency IN ('hourly', 'daily', 'weekly', 'monthly', 'yearly')),
    interval_value   INTEGER NOT NULL DEFAULT 1 CHECK (interval_value >= 1),
    by_weekday       TEXT,
    by_monthday      INTEGER CHECK (by_monthday IS NULL OR (by_monthday BETWEEN -31 AND 31 AND by_monthday != 0)),
    anchor_mode      TEXT    NOT NULL DEFAULT 'schedule' CHECK (anchor_mode IN ('schedule', 'completion')),
    timezone         TEXT    NOT NULL DEFAULT 'Europe/Berlin',
    ends_at          TEXT,
    max_occurrences  INTEGER CHECK (max_occurrences IS NULL OR max_occurrences >= 1),
    occurrence_count INTEGER NOT NULL DEFAULT 0 CHECK (occurrence_count >= 0),
    exception_dates  TEXT    NOT NULL DEFAULT '[]' CHECK (json_valid(exception_dates)),
    created_at       TEXT    NOT NULL,
    updated_at       TEXT    NOT NULL
);

INSERT INTO recurrence_rules__new (
    id, rrule_text, frequency, interval_value, by_weekday, by_monthday, anchor_mode,
    timezone, ends_at, max_occurrences, occurrence_count, exception_dates, created_at, updated_at
)
SELECT
    id, rrule_text, frequency, interval_value, by_weekday, by_monthday, anchor_mode,
    timezone, ends_at, max_occurrences, occurrence_count, exception_dates, created_at, updated_at
FROM recurrence_rules;

DROP TABLE recurrence_rules;
ALTER TABLE recurrence_rules__new RENAME TO recurrence_rules;

CREATE TRIGGER trg_events_cleanup_rule
AFTER DELETE ON events
WHEN OLD.recurrence_rule_id IS NOT NULL
BEGIN
    DELETE FROM recurrence_rules
    WHERE id = OLD.recurrence_rule_id
      AND NOT EXISTS (SELECT 1 FROM tasks WHERE recurrence_rule_id = OLD.recurrence_rule_id);
END;

PRAGMA foreign_keys = ON;
