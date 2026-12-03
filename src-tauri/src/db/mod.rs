//! SQLite-Infrastruktur: ein serialisierter Writer plus kleiner Read-Only-Pool (WAL).

pub mod capture_repo;
pub mod events_repo;
pub mod labels;
pub mod links_repo;
pub mod migrator;
pub mod notes_repo;
pub mod reminders_repo;
pub mod search_repo;
pub mod settings_repo;
pub mod tasks_repo;
pub mod taxonomy_repo;

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use r2d2_sqlite::SqliteConnectionManager;
use rusqlite::{Connection, OpenFlags, Transaction, TransactionBehavior};

use crate::error::{CoreError, CoreResult};

pub const DB_FILE_NAME: &str = "taskdock.db";
pub const BACKUP_DIR_NAME: &str = "backups";
const MAX_READERS: u32 = 4;

/// PRAGMAs, die für jede Connection gelten (siehe Architektur, Abschnitt 4).
const CONNECTION_PRAGMAS: &str = "
    PRAGMA foreign_keys = ON;
    PRAGMA busy_timeout = 5000;
    PRAGMA temp_store = MEMORY;
    PRAGMA mmap_size = 67108864;
";

/// Zusätzliche PRAGMAs, die nur die Writer-Connection setzen darf.
const WRITER_PRAGMAS: &str = "
    PRAGMA journal_mode = WAL;
    PRAGMA synchronous = NORMAL;
    PRAGMA wal_autocheckpoint = 1000;
";

pub fn apply_writer_pragmas(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute_batch(CONNECTION_PRAGMAS)?;
    conn.execute_batch(WRITER_PRAGMAS)
}

fn apply_reader_pragmas(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute_batch(CONNECTION_PRAGMAS)?;
    conn.execute_batch("PRAGMA query_only = ON;")
}

pub struct DbManager {
    path: PathBuf,
    writer: Mutex<Connection>,
    readers: r2d2::Pool<SqliteConnectionManager>,
    schema_version: i32,
}

impl DbManager {
    /// Öffnet (bzw. erstellt) die Datenbank in `data_dir`, setzt PRAGMAs und spielt
    /// ausstehende Migrationen ein. Vor Migrationen einer bestehenden DB wird ein
    /// `VACUUM INTO`-Snapshot unter `data_dir/backups/` angelegt.
    pub fn open_in_dir(data_dir: &Path) -> CoreResult<Self> {
        std::fs::create_dir_all(data_dir)?;
        Self::open(
            &data_dir.join(DB_FILE_NAME),
            &data_dir.join(BACKUP_DIR_NAME),
        )
    }

    pub fn open(path: &Path, backup_dir: &Path) -> CoreResult<Self> {
        let mut writer = Connection::open_with_flags(
            path,
            OpenFlags::SQLITE_OPEN_READ_WRITE
                | OpenFlags::SQLITE_OPEN_CREATE
                | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )?;
        apply_writer_pragmas(&writer)?;
        let report = migrator::run(&mut writer, Some(backup_dir), &migrator::embedded()?)?;
        if !report.applied.is_empty() {
            tracing::info!(applied = ?report.applied, backup = ?report.backup_path, "Migrationen eingespielt");
        }

        let manager = SqliteConnectionManager::file(path)
            .with_flags(OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX)
            .with_init(|conn| apply_reader_pragmas(conn));
        let readers = r2d2::Pool::builder()
            .max_size(MAX_READERS)
            .min_idle(Some(1))
            .connection_timeout(Duration::from_secs(5))
            .build(manager)?;

        Ok(Self {
            path: path.to_path_buf(),
            writer: Mutex::new(writer),
            readers,
            schema_version: report.current_version,
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn schema_version(&self) -> i32 {
        self.schema_version
    }

    pub fn read<T>(&self, f: impl FnOnce(&Connection) -> CoreResult<T>) -> CoreResult<T> {
        let conn = self.readers.get()?;
        f(&conn)
    }

    /// Führt `f` in einer `BEGIN IMMEDIATE`-Transaktion auf der einzigen Writer-Connection aus.
    pub fn write<T>(&self, f: impl FnOnce(&Transaction<'_>) -> CoreResult<T>) -> CoreResult<T> {
        let mut conn = self
            .writer
            .lock()
            .map_err(|_| CoreError::Conflict("Writer-Mutex vergiftet".into()))?;
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let value = f(&tx)?;
        tx.commit()?;
        Ok(value)
    }
}

/// Aktueller Zeitpunkt als ISO-8601 UTC mit Millisekunden (`YYYY-MM-DDTHH:MM:SS.sssZ`).
pub fn now_utc_iso() -> String {
    chrono::Utc::now()
        .format("%Y-%m-%dT%H:%M:%S%.3fZ")
        .to_string()
}

pub fn new_id() -> String {
    uuid::Uuid::now_v7().to_string()
}

#[cfg(test)]
pub(crate) mod test_support {
    use super::*;

    pub struct TestDb {
        pub db: DbManager,
        pub dir: tempfile::TempDir,
    }

    pub fn open_temp() -> TestDb {
        let dir = tempfile::tempdir().expect("tempdir");
        let db = DbManager::open_in_dir(dir.path()).expect("db öffnen");
        TestDb { db, dir }
    }
}

#[cfg(test)]
mod tests {
    use super::test_support::open_temp;

    #[test]
    fn opens_in_wal_mode_with_foreign_keys() {
        let t = open_temp();
        let (mode, fk): (String, i64) =
            t.db.read(|c| {
                Ok((
                    c.query_row("PRAGMA journal_mode", [], |r| r.get(0))?,
                    c.query_row("PRAGMA foreign_keys", [], |r| r.get(0))?,
                ))
            })
            .unwrap();
        assert_eq!(mode.to_lowercase(), "wal");
        assert_eq!(fk, 1);
    }

    #[test]
    fn readers_are_read_only() {
        let t = open_temp();
        let res = t.db.read(|c| {
            c.execute(
                "INSERT INTO settings (key, value_json, updated_at) VALUES ('x', '1', 'now')",
                [],
            )?;
            Ok(())
        });
        assert!(res.is_err(), "Reader-Connections dürfen nicht schreiben");
    }

    #[test]
    fn reopening_existing_db_is_idempotent() {
        let t = open_temp();
        let version = t.db.schema_version();
        drop(t.db);
        let reopened = super::DbManager::open_in_dir(t.dir.path()).unwrap();
        assert_eq!(reopened.schema_version(), version);
        let backups = std::fs::read_dir(t.dir.path().join(super::BACKUP_DIR_NAME))
            .map(|d| d.count())
            .unwrap_or(0);
        assert_eq!(backups, 0, "ohne ausstehende Migration kein Backup");
    }
}
