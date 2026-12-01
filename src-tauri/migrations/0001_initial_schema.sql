-- TaskDock – Migration 0001: initiales Schema (siehe docs/architecture.md, Abschnitt 4).
-- Eingebettet per include_dir!; Änderungen an angewandten Migrationen werden per SHA-256 erkannt.

-- ============================================================================
-- 1. SCHEMA MIGRATIONS
-- ============================================================================
CREATE TABLE IF NOT EXISTS schema_migrations (
    version       INTEGER PRIMARY KEY,
    name          TEXT    NOT NULL,
    checksum      TEXT    NOT NULL, -- SHA-256 Hex der SQL-Datei
    applied_at    TEXT    NOT NULL, -- ISO-8601 UTC
    execution_ms  INTEGER NOT NULL DEFAULT 0
) STRICT;

-- ============================================================================
-- 2. CATEGORIES (1:n Gruppierung für Tasks, Events, Notes)
-- ============================================================================
CREATE TABLE categories (
    id          TEXT    PRIMARY KEY CHECK (length(id) = 36),
    name        TEXT    NOT NULL COLLATE NOCASE UNIQUE CHECK (length(trim(name)) > 0),
    color       TEXT    NOT NULL DEFAULT '#3B82F6' CHECK (color GLOB '#[0-9A-Fa-f][0-9A-Fa-f][0-9A-Fa-f][0-9A-Fa-f][0-9A-Fa-f][0-9A-Fa-f]'),
    icon        TEXT,
    sort_order  REAL    NOT NULL DEFAULT 0.0,
    is_archived INTEGER NOT NULL DEFAULT 0 CHECK (is_archived IN (0, 1)),
    created_at  TEXT    NOT NULL,
    updated_at  TEXT    NOT NULL
);

-- ============================================================================
-- 3. TAGS (n:m Querschnittskennzeichnung über item_tags)
-- ============================================================================
CREATE TABLE tags (
    id          TEXT PRIMARY KEY CHECK (length(id) = 36),
    name        TEXT NOT NULL COLLATE NOCASE UNIQUE CHECK (length(trim(name)) > 0),
    color       TEXT CHECK (color IS NULL OR color GLOB '#[0-9A-Fa-f][0-9A-Fa-f][0-9A-Fa-f][0-9A-Fa-f][0-9A-Fa-f][0-9A-Fa-f]'),
    created_at  TEXT NOT NULL,
    updated_at  TEXT NOT NULL
);

-- ============================================================================
-- 4. RECURRENCE RULES (Wiederholungsregeln für Tasks & Events)
-- ============================================================================
CREATE TABLE recurrence_rules (
    id               TEXT    PRIMARY KEY CHECK (length(id) = 36),
    rrule_text       TEXT    NOT NULL, -- Kanonischer RFC-5545-Ausdruck, z. B. FREQ=WEEKLY;INTERVAL=1;BYDAY=MO,FR
    frequency        TEXT    NOT NULL CHECK (frequency IN ('daily', 'weekly', 'monthly', 'yearly')),
    interval_value   INTEGER NOT NULL DEFAULT 1 CHECK (interval_value >= 1),
    by_weekday       TEXT,             -- JSON-Array z. B. ["MO","WE","FR"] oder NULL
    by_monthday      INTEGER CHECK (by_monthday IS NULL OR (by_monthday BETWEEN -31 AND 31 AND by_monthday != 0)),
    -- 'schedule': nächster Termin ab altem Fälligkeitsdatum; 'completion': ab Erledigungszeitpunkt (nur Tasks)
    anchor_mode      TEXT    NOT NULL DEFAULT 'schedule' CHECK (anchor_mode IN ('schedule', 'completion')),
    timezone         TEXT    NOT NULL DEFAULT 'Europe/Berlin',
    ends_at          TEXT,             -- Optionales Serienende (ISO-8601 UTC)
    max_occurrences  INTEGER CHECK (max_occurrences IS NULL OR max_occurrences >= 1),
    occurrence_count INTEGER NOT NULL DEFAULT 0 CHECK (occurrence_count >= 0),
    exception_dates  TEXT    NOT NULL DEFAULT '[]' CHECK (json_valid(exception_dates)),
    created_at       TEXT    NOT NULL,
    updated_at       TEXT    NOT NULL
);

-- ============================================================================
-- 5. TASKS (Aufgaben)
-- ============================================================================
CREATE TABLE tasks (
    id                 TEXT    PRIMARY KEY CHECK (length(id) = 36),
    title              TEXT    NOT NULL CHECK (length(trim(title)) > 0),
    description_md     TEXT    NOT NULL DEFAULT '',
    status             TEXT    NOT NULL DEFAULT 'open' CHECK (status IN ('open', 'in_progress', 'done', 'canceled')),
    priority           INTEGER NOT NULL DEFAULT 0 CHECK (priority BETWEEN 0 AND 3), -- 0=keine, 1=niedrig, 2=mittel, 3=hoch
    category_id        TEXT    REFERENCES categories(id) ON DELETE SET NULL,
    recurrence_rule_id TEXT    REFERENCES recurrence_rules(id) ON DELETE SET NULL,
    scheduled_date     TEXT,   -- YYYY-MM-DD: Geplanter Tag für Heute-/Sidebar-Ansicht
    due_at             TEXT,   -- ISO-8601 UTC (Deadline)
    due_is_all_day     INTEGER NOT NULL DEFAULT 1 CHECK (due_is_all_day IN (0, 1)),
    estimated_minutes  INTEGER CHECK (estimated_minutes IS NULL OR estimated_minutes > 0),
    pinned             INTEGER NOT NULL DEFAULT 0 CHECK (pinned IN (0, 1)),
    sort_order         REAL    NOT NULL DEFAULT 0.0,
    completed_at       TEXT,
    created_at         TEXT    NOT NULL,
    updated_at         TEXT    NOT NULL
);

-- ============================================================================
-- 6. SUBTASKS (Checklistenpunkte innerhalb einer Aufgabe)
-- ============================================================================
CREATE TABLE subtasks (
    id           TEXT    PRIMARY KEY CHECK (length(id) = 36),
    task_id      TEXT    NOT NULL REFERENCES tasks(id) ON DELETE CASCADE,
    title        TEXT    NOT NULL CHECK (length(trim(title)) > 0),
    is_done      INTEGER NOT NULL DEFAULT 0 CHECK (is_done IN (0, 1)),
    sort_order   REAL    NOT NULL DEFAULT 0.0,
    completed_at TEXT,
    created_at   TEXT    NOT NULL,
    updated_at   TEXT    NOT NULL
);

-- ============================================================================
-- 7. EVENTS (Kalendertermine)
-- ============================================================================
CREATE TABLE events (
    id                 TEXT    PRIMARY KEY CHECK (length(id) = 36),
    title              TEXT    NOT NULL CHECK (length(trim(title)) > 0),
    description_md     TEXT    NOT NULL DEFAULT '',
    location           TEXT    NOT NULL DEFAULT '',
    category_id        TEXT    REFERENCES categories(id) ON DELETE SET NULL,
    recurrence_rule_id TEXT    REFERENCES recurrence_rules(id) ON DELETE SET NULL,
    start_at           TEXT    NOT NULL, -- ISO-8601 UTC
    end_at             TEXT    NOT NULL CHECK (end_at >= start_at),
    is_all_day         INTEGER NOT NULL DEFAULT 0 CHECK (is_all_day IN (0, 1)),
    timezone           TEXT    NOT NULL DEFAULT 'Europe/Berlin',
    status             TEXT    NOT NULL DEFAULT 'confirmed' CHECK (status IN ('confirmed', 'tentative', 'canceled')),
    created_at         TEXT    NOT NULL,
    updated_at         TEXT    NOT NULL
);

-- ============================================================================
-- 8. NOTES (Markdown-Notizen)
-- ============================================================================
CREATE TABLE notes (
    id          TEXT    PRIMARY KEY CHECK (length(id) = 36),
    title       TEXT    NOT NULL CHECK (length(trim(title)) > 0),
    content_md  TEXT    NOT NULL DEFAULT '',
    category_id TEXT    REFERENCES categories(id) ON DELETE SET NULL,
    pinned      INTEGER NOT NULL DEFAULT 0 CHECK (pinned IN (0, 1)),
    is_archived INTEGER NOT NULL DEFAULT 0 CHECK (is_archived IN (0, 1)),
    linked_date TEXT,   -- YYYY-MM-DD (optionaler Tagesbezug für Daily-Notes in Sidebar)
    created_at  TEXT    NOT NULL,
    updated_at  TEXT    NOT NULL
);

-- ============================================================================
-- 9. ITEM_TAGS (Polymorphe Zuordnung für Tasks, Events und Notes)
-- ============================================================================
CREATE TABLE item_tags (
    item_type  TEXT NOT NULL CHECK (item_type IN ('task', 'event', 'note')),
    item_id    TEXT NOT NULL CHECK (length(item_id) = 36),
    tag_id     TEXT NOT NULL REFERENCES tags(id) ON DELETE CASCADE,
    created_at TEXT NOT NULL,
    PRIMARY KEY (item_type, item_id, tag_id)
) WITHOUT ROWID;

-- ============================================================================
-- 10. REMINDERS (Erinnerungen für Tasks & Events)
-- ============================================================================
CREATE TABLE reminders (
    id             TEXT    PRIMARY KEY CHECK (length(id) = 36),
    item_type      TEXT    NOT NULL CHECK (item_type IN ('task', 'event')),
    item_id        TEXT    NOT NULL CHECK (length(item_id) = 36),
    trigger_at     TEXT    NOT NULL, -- Effektiver Auslösezeitpunkt (ISO-8601 UTC)
    offset_minutes INTEGER,          -- z. B. -15 = 15 Min vor Terminbeginn; erlaubt automatisches Nachziehen
    status         TEXT    NOT NULL DEFAULT 'pending' CHECK (status IN ('pending', 'snoozed', 'fired', 'dismissed')),
    snoozed_until  TEXT,
    fired_at       TEXT,
    created_at     TEXT    NOT NULL,
    updated_at     TEXT    NOT NULL
);

-- ============================================================================
-- 11. SETTINGS (Key/Value-Konfiguration mit JSON-Validierung)
-- ============================================================================
CREATE TABLE settings (
    key        TEXT PRIMARY KEY CHECK (length(trim(key)) > 0),
    value_json TEXT NOT NULL CHECK (json_valid(value_json)),
    updated_at TEXT NOT NULL
) WITHOUT ROWID;

-- ============================================================================
-- 12. REFERENZIELLE INTEGRITÄTS-TRIGGER FÜR POLYMORPHE TABELLEN
-- ============================================================================
CREATE TRIGGER trg_item_tags_validate_insert
BEFORE INSERT ON item_tags
BEGIN
    SELECT CASE
        WHEN NEW.item_type = 'task'  AND NOT EXISTS (SELECT 1 FROM tasks  WHERE id = NEW.item_id) THEN RAISE(ABORT, 'FK violation: task does not exist')
        WHEN NEW.item_type = 'event' AND NOT EXISTS (SELECT 1 FROM events WHERE id = NEW.item_id) THEN RAISE(ABORT, 'FK violation: event does not exist')
        WHEN NEW.item_type = 'note'  AND NOT EXISTS (SELECT 1 FROM notes  WHERE id = NEW.item_id) THEN RAISE(ABORT, 'FK violation: note does not exist')
    END;
END;

CREATE TRIGGER trg_reminders_validate_insert
BEFORE INSERT ON reminders
BEGIN
    SELECT CASE
        WHEN NEW.item_type = 'task'  AND NOT EXISTS (SELECT 1 FROM tasks  WHERE id = NEW.item_id) THEN RAISE(ABORT, 'FK violation: task does not exist')
        WHEN NEW.item_type = 'event' AND NOT EXISTS (SELECT 1 FROM events WHERE id = NEW.item_id) THEN RAISE(ABORT, 'FK violation: event does not exist')
    END;
END;

CREATE TRIGGER trg_tasks_cleanup_dependents
AFTER DELETE ON tasks
BEGIN
    DELETE FROM item_tags WHERE item_type = 'task' AND item_id = OLD.id;
    DELETE FROM reminders WHERE item_type = 'task' AND item_id = OLD.id;
END;

CREATE TRIGGER trg_events_cleanup_dependents
AFTER DELETE ON events
BEGIN
    DELETE FROM item_tags WHERE item_type = 'event' AND item_id = OLD.id;
    DELETE FROM reminders WHERE item_type = 'event' AND item_id = OLD.id;
END;

CREATE TRIGGER trg_notes_cleanup_dependents
AFTER DELETE ON notes
BEGIN
    DELETE FROM item_tags WHERE item_type = 'note' AND item_id = OLD.id;
END;

-- ============================================================================
-- 13. VOLLTEXTSUCHE (FTS5) + AUTOMATISCHE SYNCHRONISATIONS-TRIGGER
-- ============================================================================
CREATE VIRTUAL TABLE search_index USING fts5(
    item_type UNINDEXED,
    item_id   UNINDEXED,
    title,
    body,
    tags_text,
    tokenize = 'unicode61 remove_diacritics 2'
);

-- Tasks -> FTS5
CREATE TRIGGER trg_fts_tasks_ai AFTER INSERT ON tasks BEGIN
    INSERT INTO search_index (item_type, item_id, title, body, tags_text)
    VALUES ('task', NEW.id, NEW.title, NEW.description_md, '');
END;

CREATE TRIGGER trg_fts_tasks_au AFTER UPDATE OF title, description_md ON tasks BEGIN
    DELETE FROM search_index WHERE item_type = 'task' AND item_id = OLD.id;
    INSERT INTO search_index (item_type, item_id, title, body, tags_text)
    VALUES (
        'task',
        NEW.id,
        NEW.title,
        NEW.description_md || COALESCE(' ' || (SELECT group_concat(title, ' ') FROM subtasks WHERE task_id = NEW.id), ''),
        COALESCE((SELECT group_concat(t.name, ' ') FROM item_tags it JOIN tags t ON t.id = it.tag_id WHERE it.item_type = 'task' AND it.item_id = NEW.id), '')
    );
END;

CREATE TRIGGER trg_fts_tasks_ad AFTER DELETE ON tasks BEGIN
    DELETE FROM search_index WHERE item_type = 'task' AND item_id = OLD.id;
END;

-- Subtasks -> aktualisieren Task-Eintrag im FTS5
CREATE TRIGGER trg_fts_subtasks_change AFTER INSERT ON subtasks BEGIN
    DELETE FROM search_index WHERE item_type = 'task' AND item_id = NEW.task_id;
    INSERT INTO search_index (item_type, item_id, title, body, tags_text)
    SELECT 'task', tk.id, tk.title,
           tk.description_md || COALESCE(' ' || (SELECT group_concat(title, ' ') FROM subtasks WHERE task_id = tk.id), ''),
           COALESCE((SELECT group_concat(t.name, ' ') FROM item_tags it JOIN tags t ON t.id = it.tag_id WHERE it.item_type = 'task' AND it.item_id = tk.id), '')
    FROM tasks tk WHERE tk.id = NEW.task_id;
END;

CREATE TRIGGER trg_fts_subtasks_au AFTER UPDATE OF title ON subtasks BEGIN
    DELETE FROM search_index WHERE item_type = 'task' AND item_id = NEW.task_id;
    INSERT INTO search_index (item_type, item_id, title, body, tags_text)
    SELECT 'task', tk.id, tk.title,
           tk.description_md || COALESCE(' ' || (SELECT group_concat(title, ' ') FROM subtasks WHERE task_id = tk.id), ''),
           COALESCE((SELECT group_concat(t.name, ' ') FROM item_tags it JOIN tags t ON t.id = it.tag_id WHERE it.item_type = 'task' AND it.item_id = tk.id), '')
    FROM tasks tk WHERE tk.id = NEW.task_id;
END;

CREATE TRIGGER trg_fts_subtasks_ad AFTER DELETE ON subtasks BEGIN
    DELETE FROM search_index WHERE item_type = 'task' AND item_id = OLD.task_id;
    INSERT INTO search_index (item_type, item_id, title, body, tags_text)
    SELECT 'task', tk.id, tk.title,
           tk.description_md || COALESCE(' ' || (SELECT group_concat(title, ' ') FROM subtasks WHERE task_id = tk.id), ''),
           COALESCE((SELECT group_concat(t.name, ' ') FROM item_tags it JOIN tags t ON t.id = it.tag_id WHERE it.item_type = 'task' AND it.item_id = tk.id), '')
    FROM tasks tk WHERE tk.id = OLD.task_id;
END;

-- Events -> FTS5
CREATE TRIGGER trg_fts_events_ai AFTER INSERT ON events BEGIN
    INSERT INTO search_index (item_type, item_id, title, body, tags_text)
    VALUES ('event', NEW.id, NEW.title, trim(NEW.description_md || ' ' || NEW.location), '');
END;

CREATE TRIGGER trg_fts_events_au AFTER UPDATE OF title, description_md, location ON events BEGIN
    DELETE FROM search_index WHERE item_type = 'event' AND item_id = OLD.id;
    INSERT INTO search_index (item_type, item_id, title, body, tags_text)
    VALUES (
        'event',
        NEW.id,
        NEW.title,
        trim(NEW.description_md || ' ' || NEW.location),
        COALESCE((SELECT group_concat(t.name, ' ') FROM item_tags it JOIN tags t ON t.id = it.tag_id WHERE it.item_type = 'event' AND it.item_id = NEW.id), '')
    );
END;

CREATE TRIGGER trg_fts_events_ad AFTER DELETE ON events BEGIN
    DELETE FROM search_index WHERE item_type = 'event' AND item_id = OLD.id;
END;

-- Notes -> FTS5
CREATE TRIGGER trg_fts_notes_ai AFTER INSERT ON notes BEGIN
    INSERT INTO search_index (item_type, item_id, title, body, tags_text)
    VALUES ('note', NEW.id, NEW.title, NEW.content_md, '');
END;

CREATE TRIGGER trg_fts_notes_au AFTER UPDATE OF title, content_md ON notes BEGIN
    DELETE FROM search_index WHERE item_type = 'note' AND item_id = OLD.id;
    INSERT INTO search_index (item_type, item_id, title, body, tags_text)
    VALUES (
        'note',
        NEW.id,
        NEW.title,
        NEW.content_md,
        COALESCE((SELECT group_concat(t.name, ' ') FROM item_tags it JOIN tags t ON t.id = it.tag_id WHERE it.item_type = 'note' AND it.item_id = NEW.id), '')
    );
END;

CREATE TRIGGER trg_fts_notes_ad AFTER DELETE ON notes BEGIN
    DELETE FROM search_index WHERE item_type = 'note' AND item_id = OLD.id;
END;

-- Item-Tags -> aktualisieren tags_text im FTS5 automatisch
CREATE TRIGGER trg_fts_item_tags_ai AFTER INSERT ON item_tags BEGIN
    DELETE FROM search_index WHERE item_type = NEW.item_type AND item_id = NEW.item_id;
    INSERT INTO search_index (item_type, item_id, title, body, tags_text)
    SELECT 'task', tk.id, tk.title,
           tk.description_md || COALESCE(' ' || (SELECT group_concat(title, ' ') FROM subtasks WHERE task_id = tk.id), ''),
           COALESCE((SELECT group_concat(t.name, ' ') FROM item_tags it JOIN tags t ON t.id = it.tag_id WHERE it.item_type = 'task' AND it.item_id = tk.id), '')
    FROM tasks tk WHERE NEW.item_type = 'task' AND tk.id = NEW.item_id
    UNION ALL
    SELECT 'event', ev.id, ev.title,
           trim(ev.description_md || ' ' || ev.location),
           COALESCE((SELECT group_concat(t.name, ' ') FROM item_tags it JOIN tags t ON t.id = it.tag_id WHERE it.item_type = 'event' AND it.item_id = ev.id), '')
    FROM events ev WHERE NEW.item_type = 'event' AND ev.id = NEW.item_id
    UNION ALL
    SELECT 'note', nt.id, nt.title,
           nt.content_md,
           COALESCE((SELECT group_concat(t.name, ' ') FROM item_tags it JOIN tags t ON t.id = it.tag_id WHERE it.item_type = 'note' AND it.item_id = nt.id), '')
    FROM notes nt WHERE NEW.item_type = 'note' AND nt.id = NEW.item_id;
END;

CREATE TRIGGER trg_fts_item_tags_ad AFTER DELETE ON item_tags BEGIN
    DELETE FROM search_index WHERE item_type = OLD.item_type AND item_id = OLD.item_id;
    INSERT INTO search_index (item_type, item_id, title, body, tags_text)
    SELECT 'task', tk.id, tk.title,
           tk.description_md || COALESCE(' ' || (SELECT group_concat(title, ' ') FROM subtasks WHERE task_id = tk.id), ''),
           COALESCE((SELECT group_concat(t.name, ' ') FROM item_tags it JOIN tags t ON t.id = it.tag_id WHERE it.item_type = 'task' AND it.item_id = tk.id), '')
    FROM tasks tk WHERE OLD.item_type = 'task' AND tk.id = OLD.item_id
    UNION ALL
    SELECT 'event', ev.id, ev.title,
           trim(ev.description_md || ' ' || ev.location),
           COALESCE((SELECT group_concat(t.name, ' ') FROM item_tags it JOIN tags t ON t.id = it.tag_id WHERE it.item_type = 'event' AND it.item_id = ev.id), '')
    FROM events ev WHERE OLD.item_type = 'event' AND ev.id = OLD.item_id
    UNION ALL
    SELECT 'note', nt.id, nt.title,
           nt.content_md,
           COALESCE((SELECT group_concat(t.name, ' ') FROM item_tags it JOIN tags t ON t.id = it.tag_id WHERE it.item_type = 'note' AND it.item_id = nt.id), '')
    FROM notes nt WHERE OLD.item_type = 'note' AND nt.id = OLD.item_id;
END;

-- ============================================================================
-- 14. PERFORMANCE-INDIZES FÜR ALLE HOT-PATHS
-- ============================================================================
-- Tasks: Heute-/Sidebar-Ansicht, offene Aufgaben nach Deadline, Kategorie-Filter, Reihenfolge
CREATE INDEX idx_tasks_open_schedule  ON tasks (scheduled_date, priority DESC, sort_order ASC) WHERE status IN ('open', 'in_progress');
CREATE INDEX idx_tasks_open_due       ON tasks (due_at ASC) WHERE status IN ('open', 'in_progress') AND due_at IS NOT NULL;
CREATE INDEX idx_tasks_category_stat  ON tasks (category_id, status, sort_order ASC);
CREATE INDEX idx_tasks_recurrence     ON tasks (recurrence_rule_id) WHERE recurrence_rule_id IS NOT NULL;

-- Subtasks: Schnelles Laden in Anzeigereihenfolge je Task
CREATE INDEX idx_subtasks_task_order  ON subtasks (task_id, sort_order ASC);

-- Events: Zeitraum-Abfragen (Tag/Woche/Monat) + wiederkehrende Serien
CREATE INDEX idx_events_range         ON events (start_at ASC, end_at ASC) WHERE status != 'canceled';
CREATE INDEX idx_events_recurrence    ON events (recurrence_rule_id) WHERE recurrence_rule_id IS NOT NULL;
CREATE INDEX idx_events_category      ON events (category_id);

-- Notes: Pinned + zuletzt aktualisiert sowie Daily-Note-Lookup
CREATE INDEX idx_notes_active_updated ON notes (pinned DESC, updated_at DESC) WHERE is_archived = 0;
CREATE INDEX idx_notes_linked_date    ON notes (linked_date) WHERE linked_date IS NOT NULL;
CREATE INDEX idx_notes_category       ON notes (category_id);

-- Item-Tags: Umgekehrte Suche "alle Elemente mit Tag X"
CREATE INDEX idx_item_tags_by_tag     ON item_tags (tag_id, item_type, item_id);

-- Reminders: Polling des Hintergrund-Workers auf fällige Erinnerungen + Element-Lookup
CREATE INDEX idx_reminders_due_poll   ON reminders (trigger_at ASC) WHERE status IN ('pending', 'snoozed');
CREATE INDEX idx_reminders_item       ON reminders (item_type, item_id);
