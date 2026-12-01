//! Eingebettete, strikt aufsteigende SQL-Migrationen mit SHA-256-Prüfsumme und Vorab-Backup.

use std::path::{Path, PathBuf};
use std::time::Instant;

use include_dir::{include_dir, Dir};
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use sha2::{Digest, Sha256};

use crate::error::{CoreError, CoreResult};

static MIGRATIONS_DIR: Dir<'_> = include_dir!("$CARGO_MANIFEST_DIR/migrations");

const SCHEMA_MIGRATIONS_DDL: &str = "
CREATE TABLE IF NOT EXISTS schema_migrations (
    version       INTEGER PRIMARY KEY,
    name          TEXT    NOT NULL,
    checksum      TEXT    NOT NULL,
    applied_at    TEXT    NOT NULL,
    execution_ms  INTEGER NOT NULL DEFAULT 0
) STRICT;
";

#[derive(Debug, Clone)]
pub struct Migration {
    pub version: i32,
    pub name: String,
    pub sql: String,
}

impl Migration {
    pub fn checksum(&self) -> String {
        Sha256::digest(self.sql.as_bytes())
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect()
    }
}

#[derive(Debug, Default)]
pub struct MigrationReport {
    pub previous_version: i32,
    pub current_version: i32,
    pub applied: Vec<i32>,
    pub backup_path: Option<PathBuf>,
}

/// Liest alle `NNNN_name.sql`-Dateien aus dem eingebetteten `migrations/`-Verzeichnis.
pub fn embedded() -> CoreResult<Vec<Migration>> {
    let mut migrations = MIGRATIONS_DIR
        .files()
        .filter(|f| f.path().extension().is_some_and(|ext| ext == "sql"))
        .map(|f| {
            let file_name = f
                .path()
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or_default();
            let stem = file_name.trim_end_matches(".sql");
            let (num, name) = stem.split_once('_').ok_or_else(|| {
                CoreError::Migration(format!("Ungültiger Migrationsname: {file_name}"))
            })?;
            let version = num.parse::<i32>().map_err(|_| {
                CoreError::Migration(format!("Ungültige Migrationsversion: {file_name}"))
            })?;
            let sql = f
                .contents_utf8()
                .ok_or_else(|| CoreError::Migration(format!("{file_name} ist kein UTF-8")))?;
            Ok(Migration {
                version,
                name: name.to_string(),
                sql: sql.to_string(),
            })
        })
        .collect::<CoreResult<Vec<_>>>()?;
    migrations.sort_by_key(|m| m.version);
    Ok(migrations)
}

fn validate_sequence(migrations: &[Migration]) -> CoreResult<()> {
    for (idx, m) in migrations.iter().enumerate() {
        let expected = i32::try_from(idx + 1).unwrap_or(i32::MAX);
        if m.version != expected {
            return Err(CoreError::Migration(format!(
                "Migrationen müssen lückenlos ab 1 nummeriert sein (erwartet {expected}, gefunden {})",
                m.version
            )));
        }
    }
    Ok(())
}

pub fn current_version(conn: &Connection) -> CoreResult<i32> {
    let exists: Option<i64> = conn
        .query_row(
            "SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'schema_migrations'",
            [],
            |r| r.get(0),
        )
        .optional()?;
    if exists.is_none() {
        return Ok(0);
    }
    Ok(conn.query_row(
        "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
        [],
        |r| r.get(0),
    )?)
}

/// Spielt alle ausstehenden `migrations` ein. Jede Migration läuft isoliert in
/// `BEGIN IMMEDIATE … COMMIT` inklusive Eintrag in `schema_migrations`.
pub fn run(
    conn: &mut Connection,
    backup_dir: Option<&Path>,
    migrations: &[Migration],
) -> CoreResult<MigrationReport> {
    validate_sequence(migrations)?;
    conn.execute_batch(SCHEMA_MIGRATIONS_DDL)?;

    let applied: Vec<(i32, String)> = {
        let mut stmt =
            conn.prepare("SELECT version, checksum FROM schema_migrations ORDER BY version")?;
        let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
        rows.collect::<Result<_, _>>()?
    };

    for (version, checksum) in &applied {
        let Some(m) = migrations.iter().find(|m| m.version == *version) else {
            return Err(CoreError::Migration(format!(
                "Datenbank hat Schema-Version {version}, diese App-Version kennt sie nicht (Datenbank ist neuer als die App)"
            )));
        };
        if &m.checksum() != checksum {
            return Err(CoreError::Migration(format!(
                "Prüfsumme von Migration {version} ({}) stimmt nicht mit der angewandten Version überein",
                m.name
            )));
        }
    }

    let previous_version = applied.last().map_or(0, |(v, _)| *v);
    let pending: Vec<&Migration> = migrations
        .iter()
        .filter(|m| m.version > previous_version)
        .collect();
    let target_version = migrations.last().map_or(0, |m| m.version);

    let mut report = MigrationReport {
        previous_version,
        current_version: previous_version,
        ..Default::default()
    };
    if pending.is_empty() {
        return Ok(report);
    }

    if previous_version > 0 {
        if let Some(dir) = backup_dir {
            report.backup_path = Some(backup_before_migration(
                conn,
                dir,
                previous_version,
                target_version,
            )?);
        }
    }

    for m in pending {
        let started = Instant::now();
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        tx.execute_batch(&m.sql).map_err(|e| {
            CoreError::Migration(format!("Migration {} ({}): {e}", m.version, m.name))
        })?;
        let elapsed_ms = i64::try_from(started.elapsed().as_millis()).unwrap_or(i64::MAX);
        tx.execute(
            "INSERT INTO schema_migrations (version, name, checksum, applied_at, execution_ms)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                m.version,
                m.name,
                m.checksum(),
                super::now_utc_iso(),
                elapsed_ms
            ],
        )?;
        tx.commit()?;
        report.applied.push(m.version);
        report.current_version = m.version;
    }
    Ok(report)
}

fn backup_before_migration(
    conn: &Connection,
    dir: &Path,
    from: i32,
    to: i32,
) -> CoreResult<PathBuf> {
    std::fs::create_dir_all(dir)?;
    let stamp = chrono::Utc::now().format("%Y%m%dT%H%M%S%3fZ");
    let target = dir.join(format!("pre-migration-v{from}-to-v{to}-{stamp}.db"));
    let target_str = target
        .to_str()
        .ok_or_else(|| CoreError::Migration("Backup-Pfad ist kein gültiges UTF-8".into()))?;
    conn.execute("VACUUM INTO ?1", params![target_str])?;
    Ok(target)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::apply_writer_pragmas;

    const EXPECTED_TABLES: &[&str] = &[
        "schema_migrations",
        "categories",
        "tags",
        "recurrence_rules",
        "tasks",
        "subtasks",
        "events",
        "notes",
        "item_tags",
        "reminders",
        "settings",
        "search_index",
    ];

    fn memory_conn() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        apply_writer_pragmas(&conn).unwrap();
        conn
    }

    fn migrated() -> Connection {
        let mut conn = memory_conn();
        run(&mut conn, None, &embedded().unwrap()).unwrap();
        conn
    }

    fn latest_version() -> i32 {
        embedded().unwrap().last().unwrap().version
    }

    fn fake(version: i32, sql: &str) -> Migration {
        Migration {
            version,
            name: format!("test_{version}"),
            sql: sql.to_string(),
        }
    }

    #[test]
    fn embedded_migrations_are_sequential() {
        let m = embedded().unwrap();
        assert!(!m.is_empty());
        assert_eq!(m[0].version, 1);
        assert_eq!(m[0].name, "initial_schema");
        validate_sequence(&m).unwrap();
    }

    #[test]
    fn initial_schema_creates_all_tables_and_records_version() {
        let conn = migrated();
        for table in EXPECTED_TABLES {
            let found: i64 = conn
                .query_row(
                    "SELECT count(*) FROM sqlite_master WHERE name = ?1",
                    [table],
                    |r| r.get(0),
                )
                .unwrap();
            assert_eq!(found, 1, "Tabelle {table} fehlt");
        }
        assert_eq!(current_version(&conn).unwrap(), latest_version());
        let checksum: String = conn
            .query_row(
                "SELECT checksum FROM schema_migrations WHERE version = 1",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(checksum.len(), 64);
    }

    #[test]
    fn running_twice_applies_nothing() {
        let mut conn = migrated();
        let report = run(&mut conn, None, &embedded().unwrap()).unwrap();
        assert!(report.applied.is_empty());
        assert_eq!(report.current_version, latest_version());
    }

    #[test]
    fn detects_tampered_migration() {
        let mut conn = memory_conn();
        run(&mut conn, None, &[fake(1, "CREATE TABLE a (x INTEGER);")]).unwrap();
        let err = run(&mut conn, None, &[fake(1, "CREATE TABLE a (y INTEGER);")]).unwrap_err();
        assert!(matches!(err, CoreError::Migration(msg) if msg.contains("Prüfsumme")));
    }

    #[test]
    fn rejects_database_newer_than_app() {
        let mut conn = memory_conn();
        run(
            &mut conn,
            None,
            &[fake(1, "SELECT 1;"), fake(2, "SELECT 1;")],
        )
        .unwrap();
        let err = run(&mut conn, None, &[fake(1, "SELECT 1;")]).unwrap_err();
        assert!(matches!(err, CoreError::Migration(msg) if msg.contains("neuer")));
    }

    #[test]
    fn rejects_gaps_in_sequence() {
        let mut conn = memory_conn();
        let err = run(
            &mut conn,
            None,
            &[fake(1, "SELECT 1;"), fake(3, "SELECT 1;")],
        )
        .unwrap_err();
        assert!(matches!(err, CoreError::Migration(_)));
    }

    #[test]
    fn failing_migration_rolls_back_completely() {
        let mut conn = memory_conn();
        let err = run(
            &mut conn,
            None,
            &[fake(
                1,
                "CREATE TABLE ok_table (x INTEGER); THIS IS NOT SQL;",
            )],
        )
        .unwrap_err();
        assert!(matches!(err, CoreError::Migration(_)));
        let exists: i64 = conn
            .query_row(
                "SELECT count(*) FROM sqlite_master WHERE name = 'ok_table'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(exists, 0);
        assert_eq!(current_version(&conn).unwrap(), 0);
    }

    #[test]
    fn creates_backup_before_migrating_existing_db() {
        let dir = tempfile::tempdir().unwrap();
        let db_path = dir.path().join("t.db");
        let backups = dir.path().join("backups");
        let mut conn = Connection::open(&db_path).unwrap();
        apply_writer_pragmas(&conn).unwrap();

        let v1 = fake(1, "CREATE TABLE a (x INTEGER); INSERT INTO a VALUES (42);");
        let first = run(&mut conn, Some(&backups), std::slice::from_ref(&v1)).unwrap();
        assert!(
            first.backup_path.is_none(),
            "frische DB braucht kein Backup"
        );

        let report = run(
            &mut conn,
            Some(&backups),
            &[v1, fake(2, "ALTER TABLE a ADD COLUMN y TEXT;")],
        )
        .unwrap();
        assert_eq!(report.applied, vec![2]);
        let backup = report.backup_path.expect("Backup erwartet");
        let name = backup.file_name().unwrap().to_string_lossy().to_string();
        assert!(name.starts_with("pre-migration-v1-to-v2-"), "{name}");

        let snapshot = Connection::open(&backup).unwrap();
        let value: i64 = snapshot
            .query_row("SELECT x FROM a", [], |r| r.get(0))
            .unwrap();
        assert_eq!(value, 42);
        assert_eq!(current_version(&snapshot).unwrap(), 1);
    }

    #[test]
    fn check_constraints_are_enforced() {
        let conn = migrated();
        let now = "2026-01-01T00:00:00.000Z";
        let bad_status = conn.execute(
            "INSERT INTO tasks (id, title, status, created_at, updated_at) VALUES (?1, 'x', 'bogus', ?2, ?2)",
            params![crate::db::new_id(), now],
        );
        assert!(bad_status.is_err());
        let empty_title = conn.execute(
            "INSERT INTO tasks (id, title, created_at, updated_at) VALUES (?1, '   ', ?2, ?2)",
            params![crate::db::new_id(), now],
        );
        assert!(empty_title.is_err());
        let bad_json = conn.execute(
            "INSERT INTO settings (key, value_json, updated_at) VALUES ('k', '{nope', ?1)",
            params![now],
        );
        assert!(bad_json.is_err());
        let bad_range = conn.execute(
            "INSERT INTO events (id, title, start_at, end_at, created_at, updated_at)
             VALUES (?1, 'e', '2026-01-02T10:00:00.000Z', '2026-01-02T09:00:00.000Z', ?2, ?2)",
            params![crate::db::new_id(), now],
        );
        assert!(bad_range.is_err());
    }

    #[test]
    fn polymorphic_triggers_validate_and_cascade() {
        let conn = migrated();
        let now = "2026-01-01T00:00:00.000Z";
        let task_id = crate::db::new_id();
        let tag_id = crate::db::new_id();
        conn.execute(
            "INSERT INTO tasks (id, title, created_at, updated_at) VALUES (?1, 'Steuer', ?2, ?2)",
            params![task_id, now],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO tags (id, name, created_at, updated_at) VALUES (?1, 'finanzen', ?2, ?2)",
            params![tag_id, now],
        )
        .unwrap();

        let orphan = conn.execute(
            "INSERT INTO item_tags (item_type, item_id, tag_id, created_at) VALUES ('task', ?1, ?2, ?3)",
            params![crate::db::new_id(), tag_id, now],
        );
        assert!(
            orphan.is_err(),
            "Tag-Zuordnung zu nicht existierender Aufgabe muss scheitern"
        );

        conn.execute(
            "INSERT INTO item_tags (item_type, item_id, tag_id, created_at) VALUES ('task', ?1, ?2, ?3)",
            params![task_id, tag_id, now],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO reminders (id, item_type, item_id, trigger_at, created_at, updated_at)
             VALUES (?1, 'task', ?2, ?3, ?3, ?3)",
            params![crate::db::new_id(), task_id, now],
        )
        .unwrap();

        conn.execute("DELETE FROM tasks WHERE id = ?1", [&task_id])
            .unwrap();
        let leftovers: i64 = conn
            .query_row(
                "SELECT (SELECT count(*) FROM item_tags) + (SELECT count(*) FROM reminders)
                      + (SELECT count(*) FROM search_index WHERE item_id = ?1)",
                [&task_id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(leftovers, 0);
    }

    #[test]
    fn fts_index_tracks_tasks_subtasks_and_tags_with_diacritics() {
        let conn = migrated();
        let now = "2026-01-01T00:00:00.000Z";
        let task_id = crate::db::new_id();
        let tag_id = crate::db::new_id();
        conn.execute(
            "INSERT INTO tasks (id, title, created_at, updated_at) VALUES (?1, 'Steuererklärung abgeben', ?2, ?2)",
            params![task_id, now],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO subtasks (id, task_id, title, created_at, updated_at) VALUES (?1, ?2, 'Belege scannen', ?3, ?3)",
            params![crate::db::new_id(), task_id, now],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO tags (id, name, created_at, updated_at) VALUES (?1, 'finanzamt', ?2, ?2)",
            params![tag_id, now],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO item_tags (item_type, item_id, tag_id, created_at) VALUES ('task', ?1, ?2, ?3)",
            params![task_id, tag_id, now],
        )
        .unwrap();

        let hits = |q: &str| -> i64 {
            conn.query_row(
                "SELECT count(*) FROM search_index WHERE search_index MATCH ?1 AND item_id = ?2",
                params![q, task_id],
                |r| r.get(0),
            )
            .unwrap()
        };
        assert_eq!(hits("Steuererklarung"), 1, "Diakritika-Toleranz");
        assert_eq!(hits("Belege"), 1, "Subtask-Indexierung");
        assert_eq!(hits("finanzamt"), 1, "Tag-Indexierung");
        let rows: i64 = conn
            .query_row(
                "SELECT count(*) FROM search_index WHERE item_id = ?1",
                [&task_id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(rows, 1, "genau ein FTS-Eintrag pro Aufgabe");
    }
}
