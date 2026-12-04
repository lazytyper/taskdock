use rusqlite::{params, Connection};

use crate::core::settings::{AppSettings, SettingsPatch};
use crate::error::CoreResult;

pub fn load(conn: &Connection) -> CoreResult<AppSettings> {
    let mut stmt = conn.prepare_cached("SELECT key, value_json FROM settings")?;
    let rows: Vec<(String, String)> = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?;
    Ok(AppSettings::from_pairs(
        rows.iter().map(|(k, v)| (k.as_str(), v.as_str())),
    ))
}

/// Schreibt alle gesetzten Felder des Patches; gibt die geänderten Keys zurück.
pub fn apply_patch(conn: &Connection, patch: &SettingsPatch) -> CoreResult<Vec<&'static str>> {
    let pairs = patch.to_pairs()?;
    let now = super::now_utc_iso();
    let mut stmt = conn.prepare_cached(
        "INSERT INTO settings (key, value_json, updated_at) VALUES (?1, ?2, ?3)
         ON CONFLICT(key) DO UPDATE SET value_json = excluded.value_json, updated_at = excluded.updated_at",
    )?;
    for (key, json) in &pairs {
        stmt.execute(params![key, json, now])?;
    }
    Ok(pairs.into_iter().map(|(k, _)| k).collect())
}

/// Liest einen einzelnen JSON-Wert; `None`, wenn der Key fehlt.
pub fn load_json(conn: &Connection, key: &str) -> CoreResult<Option<String>> {
    let mut stmt = conn.prepare_cached("SELECT value_json FROM settings WHERE key = ?1")?;
    let mut rows = stmt.query(params![key])?;
    Ok(rows.next()?.map(|r| r.get(0)).transpose()?)
}

pub fn store_json(conn: &Connection, key: &str, json: &str) -> CoreResult<()> {
    conn.prepare_cached(
        "INSERT INTO settings (key, value_json, updated_at) VALUES (?1, ?2, ?3)
         ON CONFLICT(key) DO UPDATE SET value_json = excluded.value_json, updated_at = excluded.updated_at",
    )?
    .execute(params![key, json, super::now_utc_iso()])?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::settings::{Locale, ThemePreference, WeekStart};
    use crate::db::test_support::open_temp;

    #[test]
    fn defaults_then_roundtrip_patch() {
        let t = open_temp();
        assert_eq!(t.db.read(load).unwrap(), AppSettings::default());

        let changed =
            t.db.write(|tx| {
                apply_patch(
                    tx,
                    &SettingsPatch {
                        theme: Some(ThemePreference::Dark),
                        week_start: Some(WeekStart::Sunday),
                        sound_enabled: Some(false),
                        ..Default::default()
                    },
                )
            })
            .unwrap();
        assert_eq!(changed, vec!["theme", "week_start", "sound_enabled"]);

        let loaded = t.db.read(load).unwrap();
        assert_eq!(loaded.theme, ThemePreference::Dark);
        assert_eq!(loaded.week_start, WeekStart::Sunday);
        assert_eq!(loaded.locale, Locale::De);
        assert!(!loaded.sound_enabled);

        t.db.write(|tx| {
            apply_patch(
                tx,
                &SettingsPatch {
                    theme: Some(ThemePreference::Light),
                    ..Default::default()
                },
            )
        })
        .unwrap();
        assert_eq!(t.db.read(load).unwrap().theme, ThemePreference::Light);
    }

    #[test]
    fn raw_json_roundtrip() {
        let t = open_temp();
        assert_eq!(t.db.read(|c| load_json(c, "window_state")).unwrap(), None);
        t.db.write(|tx| store_json(tx, "window_state", "{\"visible\":true}"))
            .unwrap();
        t.db.write(|tx| store_json(tx, "window_state", "{\"visible\":false}"))
            .unwrap();
        assert_eq!(
            t.db.read(|c| load_json(c, "window_state"))
                .unwrap()
                .as_deref(),
            Some("{\"visible\":false}")
        );
    }
}
