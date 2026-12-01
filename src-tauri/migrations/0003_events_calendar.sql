-- Terminplanung: Farbe, Erinnerungs-Vorlauf, Serien-Ausnahmen und ICS-UID.
-- (Bei einem Rebase hinter andere Migrationen wird die Datei nur umbenannt; der Inhalt bleibt.)

ALTER TABLE events ADD COLUMN color TEXT
    CHECK (color IS NULL OR color GLOB '#[0-9A-Fa-f][0-9A-Fa-f][0-9A-Fa-f][0-9A-Fa-f][0-9A-Fa-f][0-9A-Fa-f]');

-- Vorlauf der Erinnerung in Minuten vor Beginn (0 = zum Beginn); NULL = keine Erinnerung.
-- Quelle der Wahrheit; die Zeile in `reminders` wird daraus abgeleitet.
ALTER TABLE events ADD COLUMN reminder_minutes INTEGER
    CHECK (reminder_minutes IS NULL OR reminder_minutes >= 0);

-- Einzelinstanz einer Serie: verweist auf den Serien-Termin und den ursprünglichen
-- Beginn des ersetzten Slots (UTC, identisch mit dem Eintrag in exception_dates).
ALTER TABLE events ADD COLUMN series_id TEXT REFERENCES events(id) ON DELETE CASCADE;
ALTER TABLE events ADD COLUMN original_start_at TEXT;

-- UID aus/für iCalendar; dient der Duplikaterkennung beim Import.
ALTER TABLE events ADD COLUMN ical_uid TEXT;

CREATE UNIQUE INDEX idx_events_ical_uid    ON events (ical_uid) WHERE ical_uid IS NOT NULL;
CREATE UNIQUE INDEX idx_events_series_slot ON events (series_id, original_start_at) WHERE series_id IS NOT NULL;

-- Regeln gehören genau einem Termin; sie werden mit ihm gelöscht.
CREATE TRIGGER trg_events_cleanup_rule
AFTER DELETE ON events
WHEN OLD.recurrence_rule_id IS NOT NULL
BEGIN
    DELETE FROM recurrence_rules
    WHERE id = OLD.recurrence_rule_id
      AND NOT EXISTS (SELECT 1 FROM tasks WHERE recurrence_rule_id = OLD.recurrence_rule_id);
END;
