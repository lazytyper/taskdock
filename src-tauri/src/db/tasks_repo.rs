use rusqlite::{params, Connection, Row};

use crate::core::models::{TaskFilter, TaskScope, TaskStatus, TaskSummary};
use crate::error::CoreResult;

const DEFAULT_LIMIT: u32 = 500;

fn map_summary(row: &Row<'_>) -> rusqlite::Result<TaskSummary> {
    let status: String = row.get("status")?;
    Ok(TaskSummary {
        id: row.get("id")?,
        title: row.get("title")?,
        status: TaskStatus::parse(&status).unwrap_or(TaskStatus::Open),
        priority: row.get("priority")?,
        category_id: row.get("category_id")?,
        scheduled_date: row.get("scheduled_date")?,
        due_at: row.get("due_at")?,
        due_is_all_day: row.get("due_is_all_day")?,
        pinned: row.get("pinned")?,
        is_recurring: row.get("is_recurring")?,
        subtasks_done: row.get("subtasks_done")?,
        subtasks_total: row.get("subtasks_total")?,
        completed_at: row.get("completed_at")?,
        updated_at: row.get("updated_at")?,
    })
}

pub fn list(conn: &Connection, filter: &TaskFilter) -> CoreResult<Vec<TaskSummary>> {
    let scope = match filter.scope {
        TaskScope::Open => "open",
        TaskScope::Closed => "closed",
        TaskScope::All => "all",
    };
    let mut stmt = conn.prepare_cached(
        "SELECT t.id, t.title, t.status, t.priority, t.category_id, t.scheduled_date, t.due_at,
                t.due_is_all_day, t.pinned, t.recurrence_rule_id IS NOT NULL AS is_recurring,
                t.completed_at, t.updated_at,
                COALESCE(s.done, 0) AS subtasks_done, COALESCE(s.total, 0) AS subtasks_total
         FROM tasks t
         LEFT JOIN (
             SELECT task_id, SUM(is_done) AS done, COUNT(*) AS total
             FROM subtasks GROUP BY task_id
         ) s ON s.task_id = t.id
         WHERE (?1 = 'all'
                OR (?1 = 'open' AND t.status IN ('open', 'in_progress'))
                OR (?1 = 'closed' AND t.status IN ('done', 'canceled')))
           AND ((?2 IS NULL AND ?3 IS NULL)
                OR t.scheduled_date <= ?2
                OR t.due_at < ?3)
         ORDER BY
           CASE WHEN ?1 = 'closed' THEN t.completed_at END DESC,
           t.pinned DESC, t.priority DESC, t.due_at IS NULL, t.due_at, t.sort_order, t.id
         LIMIT ?4",
    )?;
    let rows = stmt.query_map(
        params![
            scope,
            filter.scheduled_until,
            filter.due_before,
            filter.limit.unwrap_or(DEFAULT_LIMIT)
        ],
        map_summary,
    )?;
    Ok(rows.collect::<Result<_, _>>()?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::test_support::open_temp;

    fn insert(tx: &Connection, title: &str, status: &str, scheduled: Option<&str>) -> String {
        let id = crate::db::new_id();
        let now = crate::db::now_utc_iso();
        tx.execute(
            "INSERT INTO tasks (id, title, status, scheduled_date, created_at, updated_at, completed_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?5, CASE WHEN ?3 = 'done' THEN ?5 END)",
            params![id, title, status, scheduled, now],
        )
        .unwrap();
        id
    }

    #[test]
    fn filters_by_scope_and_schedule() {
        let t = open_temp();
        t.db.write(|tx| {
            let a = insert(tx, "Heute", "open", Some("2026-03-10"));
            insert(tx, "Später", "open", Some("2026-03-20"));
            insert(tx, "Erledigt", "done", None);
            tx.execute(
                "INSERT INTO subtasks (id, task_id, title, is_done, created_at, updated_at)
                 VALUES (?1, ?2, 'a', 1, 'x', 'x'), (?3, ?2, 'b', 0, 'x', 'x')",
                params![crate::db::new_id(), a, crate::db::new_id()],
            )?;
            Ok(())
        })
        .unwrap();

        let open = t.db.read(|c| list(c, &TaskFilter::default())).unwrap();
        assert_eq!(open.len(), 2);

        let today =
            t.db.read(|c| {
                list(
                    c,
                    &TaskFilter {
                        scheduled_until: Some("2026-03-10".into()),
                        ..Default::default()
                    },
                )
            })
            .unwrap();
        assert_eq!(today.len(), 1);
        assert_eq!(today[0].title, "Heute");
        assert_eq!((today[0].subtasks_done, today[0].subtasks_total), (1, 2));

        let closed =
            t.db.read(|c| {
                list(
                    c,
                    &TaskFilter {
                        scope: TaskScope::Closed,
                        ..Default::default()
                    },
                )
            })
            .unwrap();
        assert_eq!(closed.len(), 1);
        assert_eq!(closed[0].status, TaskStatus::Done);
    }
}
