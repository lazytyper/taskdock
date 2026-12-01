-- ============================================================================
-- 0002: Notiz-Favoriten und Verknüpfungen Notiz ↔ Aufgabe/Termin
-- ============================================================================

ALTER TABLE notes ADD COLUMN is_favorite INTEGER NOT NULL DEFAULT 0 CHECK (is_favorite IN (0, 1));

-- n:m-Verknüpfung einer Notiz mit Aufgaben oder Terminen (polymorph wie item_tags).
CREATE TABLE note_links (
    note_id    TEXT NOT NULL REFERENCES notes(id) ON DELETE CASCADE,
    item_type  TEXT NOT NULL CHECK (item_type IN ('task', 'event')),
    item_id    TEXT NOT NULL CHECK (length(item_id) = 36),
    created_at TEXT NOT NULL,
    PRIMARY KEY (note_id, item_type, item_id)
) WITHOUT ROWID;

CREATE TRIGGER trg_note_links_validate_insert
BEFORE INSERT ON note_links
BEGIN
    SELECT CASE
        WHEN NEW.item_type = 'task'  AND NOT EXISTS (SELECT 1 FROM tasks  WHERE id = NEW.item_id) THEN RAISE(ABORT, 'FK violation: task does not exist')
        WHEN NEW.item_type = 'event' AND NOT EXISTS (SELECT 1 FROM events WHERE id = NEW.item_id) THEN RAISE(ABORT, 'FK violation: event does not exist')
    END;
END;

CREATE TRIGGER trg_note_links_cleanup_task
AFTER DELETE ON tasks
BEGIN
    DELETE FROM note_links WHERE item_type = 'task' AND item_id = OLD.id;
END;

CREATE TRIGGER trg_note_links_cleanup_event
AFTER DELETE ON events
BEGIN
    DELETE FROM note_links WHERE item_type = 'event' AND item_id = OLD.id;
END;

-- Rückwärtssuche „Notizen zu Aufgabe/Termin X“
CREATE INDEX idx_note_links_item ON note_links (item_type, item_id);

-- Favoriten-Filter in der Notizliste
CREATE INDEX idx_notes_favorite_updated ON notes (updated_at DESC) WHERE is_favorite = 1 AND is_archived = 0;
