-- ============================================================================
-- 0004: Linksammlung (Bookmarks) inkl. Auto-Kategorie, Tags, Relationen und FTS
-- ============================================================================

CREATE TABLE links (
    id           TEXT    PRIMARY KEY CHECK (length(id) = 36),
    url          TEXT    NOT NULL CHECK (length(trim(url)) > 0),
    title        TEXT    NOT NULL CHECK (length(trim(title)) > 0),
    description  TEXT    NOT NULL DEFAULT '',
    -- Heuristische Kategorie aus Host/Pfad (kein Cloud-Lookup nötig)
    category     TEXT    NOT NULL DEFAULT 'webpage' CHECK (category IN (
        'youtube_video', 'social_post', 'song', 'webpage', 'article', 'other'
    )),
    is_favorite  INTEGER NOT NULL DEFAULT 0 CHECK (is_favorite IN (0, 1)),
    created_at   TEXT    NOT NULL,
    updated_at   TEXT    NOT NULL
);

CREATE INDEX idx_links_category_updated ON links (category, updated_at DESC);
CREATE INDEX idx_links_favorite_updated ON links (updated_at DESC) WHERE is_favorite = 1;
CREATE INDEX idx_links_url ON links (url);

-- Eigene Tag-Junction (item_tags-CHECK lässt sich in SQLite nicht erweitern,
-- ohne Dutzende abhängiger Trigger neu aufzubauen).
CREATE TABLE link_tags (
    link_id    TEXT NOT NULL REFERENCES links(id) ON DELETE CASCADE,
    tag_id     TEXT NOT NULL REFERENCES tags(id) ON DELETE CASCADE,
    created_at TEXT NOT NULL,
    PRIMARY KEY (link_id, tag_id)
) WITHOUT ROWID;

CREATE INDEX idx_link_tags_by_tag ON link_tags (tag_id, link_id);

-- n:m-Verknüpfung Link ↔ Aufgabe/Notiz (analog zu note_links)
CREATE TABLE link_relations (
    link_id    TEXT NOT NULL REFERENCES links(id) ON DELETE CASCADE,
    item_type  TEXT NOT NULL CHECK (item_type IN ('task', 'note')),
    item_id    TEXT NOT NULL CHECK (length(item_id) = 36),
    created_at TEXT NOT NULL,
    PRIMARY KEY (link_id, item_type, item_id)
) WITHOUT ROWID;

CREATE TRIGGER trg_link_relations_validate_insert
BEFORE INSERT ON link_relations
BEGIN
    SELECT CASE
        WHEN NEW.item_type = 'task' AND NOT EXISTS (SELECT 1 FROM tasks WHERE id = NEW.item_id)
            THEN RAISE(ABORT, 'FK violation: task does not exist')
        WHEN NEW.item_type = 'note' AND NOT EXISTS (SELECT 1 FROM notes WHERE id = NEW.item_id)
            THEN RAISE(ABORT, 'FK violation: note does not exist')
    END;
END;

CREATE TRIGGER trg_link_relations_cleanup_task
AFTER DELETE ON tasks
BEGIN
    DELETE FROM link_relations WHERE item_type = 'task' AND item_id = OLD.id;
END;

CREATE TRIGGER trg_link_relations_cleanup_note
AFTER DELETE ON notes
BEGIN
    DELETE FROM link_relations WHERE item_type = 'note' AND item_id = OLD.id;
END;

CREATE INDEX idx_link_relations_item ON link_relations (item_type, item_id);

-- FTS für Links
CREATE TRIGGER trg_fts_links_ai AFTER INSERT ON links BEGIN
    INSERT INTO search_index (item_type, item_id, title, body, tags_text)
    VALUES ('link', NEW.id, NEW.title, trim(NEW.url || ' ' || NEW.description || ' ' || NEW.category), '');
END;

CREATE TRIGGER trg_fts_links_au AFTER UPDATE OF title, url, description, category ON links BEGIN
    DELETE FROM search_index WHERE item_type = 'link' AND item_id = OLD.id;
    INSERT INTO search_index (item_type, item_id, title, body, tags_text)
    VALUES (
        'link',
        NEW.id,
        NEW.title,
        trim(NEW.url || ' ' || NEW.description || ' ' || NEW.category),
        COALESCE((SELECT group_concat(t.name, ' ') FROM link_tags lt JOIN tags t ON t.id = lt.tag_id WHERE lt.link_id = NEW.id), '')
    );
END;

CREATE TRIGGER trg_fts_links_ad AFTER DELETE ON links BEGIN
    DELETE FROM search_index WHERE item_type = 'link' AND item_id = OLD.id;
END;

CREATE TRIGGER trg_fts_link_tags_ai AFTER INSERT ON link_tags BEGIN
    DELETE FROM search_index WHERE item_type = 'link' AND item_id = NEW.link_id;
    INSERT INTO search_index (item_type, item_id, title, body, tags_text)
    SELECT 'link', lk.id, lk.title,
           trim(lk.url || ' ' || lk.description || ' ' || lk.category),
           COALESCE((SELECT group_concat(t.name, ' ') FROM link_tags lt JOIN tags t ON t.id = lt.tag_id WHERE lt.link_id = lk.id), '')
    FROM links lk WHERE lk.id = NEW.link_id;
END;

CREATE TRIGGER trg_fts_link_tags_ad AFTER DELETE ON link_tags BEGIN
    DELETE FROM search_index WHERE item_type = 'link' AND item_id = OLD.link_id;
    INSERT INTO search_index (item_type, item_id, title, body, tags_text)
    SELECT 'link', lk.id, lk.title,
           trim(lk.url || ' ' || lk.description || ' ' || lk.category),
           COALESCE((SELECT group_concat(t.name, ' ') FROM link_tags lt JOIN tags t ON t.id = lt.tag_id WHERE lt.link_id = lk.id), '')
    FROM links lk WHERE lk.id = OLD.link_id;
END;
