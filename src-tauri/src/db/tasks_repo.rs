//! Persistenz der Aufgaben inkl. Unteraufgaben, Erinnerungen und Wiederholungsregeln.

use rusqlite::{params, Connection, OptionalExtension, Row};

use crate::core::models::{
    ItemType, TagRef, TaskFilter, TaskScope, TaskSort, TaskStatus, TaskSummary,
};
use crate::core::task_models::{
    CategoryRef, RecurrenceDto, RecurrenceInput, SubtaskDto, TaskDetail, TaskReminderDto,
};
use crate::core::task_recurrence::{AnchorMode, RecurrenceFrequency, RecurrenceSpec};
use crate::db::{labels, new_id, now_utc_iso};
use crate::error::{CoreError, CoreResult};

const DEFAULT_LIMIT: u32 = 500;
/// Abstand beim Neuvergeben der Reihenfolge und für neue Aufgaben am Listenende.
pub const SORT_STEP: f64 = 1024.0;
const MIN_SORT_GAP: f64 = 1e-6;

#[derive(Debug, Clone, PartialEq)]
pub struct TaskRow {
    pub id: String,
    pub title: String,
    pub description_md: String,
    pub status: String,
    pub priority: u8,
    pub category_id: Option<String>,
    pub recurrence_rule_id: Option<String>,
    pub scheduled_date: Option<String>,
    pub due_at: Option<String>,
    pub due_is_all_day: bool,
    pub estimated_minutes: Option<u32>,
    pub pinned: bool,
    pub sort_order: f64,
    pub completed_at: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RuleRow {
    pub id: String,
    pub rrule_text: String,
    pub frequency: String,
    pub interval_value: u32,
    pub by_weekday: Option<String>,
    pub by_monthday: Option<i32>,
    pub anchor_mode: String,
    pub timezone: String,
    pub ends_at: Option<String>,
    pub max_occurrences: Option<u32>,
    pub occurrence_count: u32,
    pub exception_dates: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SubtaskRow {
    pub id: String,
    pub task_id: String,
    pub title: String,
    pub is_done: bool,
    pub sort_order: f64,
    pub completed_at: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ReminderRow {
    pub id: String,
    pub trigger_at: String,
    pub offset_minutes: Option<i32>,
    pub status: String,
    pub snoozed_until: Option<String>,
    pub fired_at: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

fn map_task_row(row: &Row<'_>) -> rusqlite::Result<TaskRow> {
    Ok(TaskRow {
        id: row.get("id")?,
        title: row.get("title")?,
        description_md: row.get("description_md")?,
        status: row.get("status")?,
        priority: row.get("priority")?,
        category_id: row.get("category_id")?,
        recurrence_rule_id: row.get("recurrence_rule_id")?,
        scheduled_date: row.get("scheduled_date")?,
        due_at: row.get("due_at")?,
        due_is_all_day: row.get("due_is_all_day")?,
        estimated_minutes: row.get("estimated_minutes")?,
        pinned: row.get("pinned")?,
        sort_order: row.get("sort_order")?,
        completed_at: row.get("completed_at")?,
        created_at: row.get("created_at")?,
        updated_at: row.get("updated_at")?,
    })
}

pub fn load_row(conn: &Connection, id: &str) -> CoreResult<Option<TaskRow>> {
    Ok(conn
        .query_row("SELECT * FROM tasks WHERE id = ?1", [id], map_task_row)
        .optional()?)
}

pub fn require_row(conn: &Connection, id: &str) -> CoreResult<TaskRow> {
    load_row(conn, id)?.ok_or_else(|| CoreError::NotFound(format!("Aufgabe {id}")))
}

pub fn insert_row(conn: &Connection, row: &TaskRow) -> CoreResult<()> {
    conn.execute(
        "INSERT INTO tasks (id, title, description_md, status, priority, category_id,
            recurrence_rule_id, scheduled_date, due_at, due_is_all_day, estimated_minutes,
            pinned, sort_order, completed_at, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16)",
        params![
            row.id,
            row.title,
            row.description_md,
            row.status,
            row.priority,
            row.category_id,
            row.recurrence_rule_id,
            row.scheduled_date,
            row.due_at,
            row.due_is_all_day,
            row.estimated_minutes,
            row.pinned,
            row.sort_order,
            row.completed_at,
            row.created_at,
            row.updated_at
        ],
    )?;
    Ok(())
}

pub fn update_row(conn: &Connection, row: &TaskRow) -> CoreResult<()> {
    let changed = conn.execute(
        "UPDATE tasks SET title = ?2, description_md = ?3, status = ?4, priority = ?5,
            category_id = ?6, recurrence_rule_id = ?7, scheduled_date = ?8, due_at = ?9,
            due_is_all_day = ?10, estimated_minutes = ?11, pinned = ?12, sort_order = ?13,
            completed_at = ?14, updated_at = ?15
         WHERE id = ?1",
        params![
            row.id,
            row.title,
            row.description_md,
            row.status,
            row.priority,
            row.category_id,
            row.recurrence_rule_id,
            row.scheduled_date,
            row.due_at,
            row.due_is_all_day,
            row.estimated_minutes,
            row.pinned,
            row.sort_order,
            row.completed_at,
            row.updated_at
        ],
    )?;
    if changed == 0 {
        return Err(CoreError::NotFound(format!("Aufgabe {}", row.id)));
    }
    Ok(())
}

/// Löscht die Aufgabe (Unteraufgaben per Kaskade, Tags/Erinnerungen per Trigger).
pub fn delete_row(conn: &Connection, id: &str) -> CoreResult<bool> {
    Ok(conn.execute("DELETE FROM tasks WHERE id = ?1", [id])? > 0)
}

pub fn next_sort_order(conn: &Connection) -> CoreResult<f64> {
    let max: Option<f64> = conn.query_row("SELECT MAX(sort_order) FROM tasks", [], |r| r.get(0))?;
    Ok(max.map_or(SORT_STEP, |m| m.max(0.0) + SORT_STEP))
}

pub fn load_rule(conn: &Connection, id: &str) -> CoreResult<Option<RuleRow>> {
    Ok(conn
        .query_row(
            "SELECT id, rrule_text, frequency, interval_value, by_weekday, by_monthday, anchor_mode,
                    timezone, ends_at, max_occurrences, occurrence_count, exception_dates,
                    created_at, updated_at
             FROM recurrence_rules WHERE id = ?1",
            [id],
            |r| {
                Ok(RuleRow {
                    id: r.get(0)?,
                    rrule_text: r.get(1)?,
                    frequency: r.get(2)?,
                    interval_value: r.get(3)?,
                    by_weekday: r.get(4)?,
                    by_monthday: r.get(5)?,
                    anchor_mode: r.get(6)?,
                    timezone: r.get(7)?,
                    ends_at: r.get(8)?,
                    max_occurrences: r.get(9)?,
                    occurrence_count: r.get(10)?,
                    exception_dates: r.get(11)?,
                    created_at: r.get(12)?,
                    updated_at: r.get(13)?,
                })
            },
        )
        .optional()?)
}

/// Legt die Regel an bzw. aktualisiert sie (ohne `REPLACE`, damit Fremdschlüssel von
/// Aufgaben und Terminen nicht auf `NULL` gesetzt werden).
pub fn upsert_rule(conn: &Connection, rule: &RuleRow) -> CoreResult<()> {
    conn.execute(
        "INSERT INTO recurrence_rules (id, rrule_text, frequency, interval_value, by_weekday,
            by_monthday, anchor_mode, timezone, ends_at, max_occurrences, occurrence_count,
            exception_dates, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)
         ON CONFLICT(id) DO UPDATE SET rrule_text = excluded.rrule_text,
            frequency = excluded.frequency, interval_value = excluded.interval_value,
            by_weekday = excluded.by_weekday, by_monthday = excluded.by_monthday,
            anchor_mode = excluded.anchor_mode, timezone = excluded.timezone,
            ends_at = excluded.ends_at, max_occurrences = excluded.max_occurrences,
            occurrence_count = excluded.occurrence_count,
            exception_dates = excluded.exception_dates, updated_at = excluded.updated_at",
        params![
            rule.id,
            rule.rrule_text,
            rule.frequency,
            rule.interval_value,
            rule.by_weekday,
            rule.by_monthday,
            rule.anchor_mode,
            rule.timezone,
            rule.ends_at,
            rule.max_occurrences,
            rule.occurrence_count,
            rule.exception_dates,
            rule.created_at,
            rule.updated_at
        ],
    )?;
    Ok(())
}

/// Entfernt die Regel, sobald weder Aufgaben noch Termine auf sie verweisen.
pub fn delete_rule_if_orphan(conn: &Connection, rule_id: &str) -> CoreResult<()> {
    conn.execute(
        "DELETE FROM recurrence_rules WHERE id = ?1
           AND NOT EXISTS (SELECT 1 FROM tasks WHERE recurrence_rule_id = ?1)
           AND NOT EXISTS (SELECT 1 FROM events WHERE recurrence_rule_id = ?1)",
        [rule_id],
    )?;
    Ok(())
}

pub fn rule_row_from_input(
    id: String,
    input: &RecurrenceInput,
    timezone: &str,
    occurrence_count: u32,
    created_at: String,
) -> RuleRow {
    let spec = &input.spec;
    RuleRow {
        id,
        rrule_text: spec.rrule_text(),
        frequency: spec.frequency.as_str().to_string(),
        interval_value: spec.interval,
        by_weekday: (!spec.by_weekday.is_empty())
            .then(|| serde_json::to_string(&spec.by_weekday).unwrap_or_else(|_| "[]".into())),
        by_monthday: spec.by_monthday,
        anchor_mode: input.anchor_mode.as_str().to_string(),
        timezone: timezone.to_string(),
        ends_at: input.ends_at.clone(),
        max_occurrences: input.max_occurrences,
        occurrence_count,
        exception_dates: "[]".to_string(),
        created_at,
        updated_at: now_utc_iso(),
    }
}

pub fn spec_from_rule(rule: &RuleRow) -> CoreResult<RecurrenceSpec> {
    let frequency = RecurrenceFrequency::parse(&rule.frequency)
        .ok_or_else(|| CoreError::Conflict(format!("Unbekannte Frequenz {}", rule.frequency)))?;
    let by_weekday: Vec<String> = match &rule.by_weekday {
        Some(json) => serde_json::from_str(json)?,
        None => Vec::new(),
    };
    Ok(RecurrenceSpec {
        frequency,
        interval: rule.interval_value,
        by_weekday,
        by_monthday: rule.by_monthday,
    })
}

pub fn load_subtasks(conn: &Connection, task_id: &str) -> CoreResult<Vec<SubtaskRow>> {
    let mut stmt = conn.prepare_cached(
        "SELECT id, task_id, title, is_done, sort_order, completed_at, created_at, updated_at
         FROM subtasks WHERE task_id = ?1 ORDER BY sort_order, id",
    )?;
    let rows = stmt.query_map([task_id], map_subtask)?;
    Ok(rows.collect::<Result<_, _>>()?)
}

fn map_subtask(r: &Row<'_>) -> rusqlite::Result<SubtaskRow> {
    Ok(SubtaskRow {
        id: r.get(0)?,
        task_id: r.get(1)?,
        title: r.get(2)?,
        is_done: r.get(3)?,
        sort_order: r.get(4)?,
        completed_at: r.get(5)?,
        created_at: r.get(6)?,
        updated_at: r.get(7)?,
    })
}

pub fn load_subtask(conn: &Connection, id: &str) -> CoreResult<Option<SubtaskRow>> {
    Ok(conn
        .query_row(
            "SELECT id, task_id, title, is_done, sort_order, completed_at, created_at, updated_at
             FROM subtasks WHERE id = ?1",
            [id],
            map_subtask,
        )
        .optional()?)
}

pub fn insert_subtask(conn: &Connection, row: &SubtaskRow) -> CoreResult<()> {
    conn.execute(
        "INSERT INTO subtasks (id, task_id, title, is_done, sort_order, completed_at, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            row.id,
            row.task_id,
            row.title,
            row.is_done,
            row.sort_order,
            row.completed_at,
            row.created_at,
            row.updated_at
        ],
    )?;
    Ok(())
}

pub fn update_subtask(conn: &Connection, row: &SubtaskRow) -> CoreResult<()> {
    conn.execute(
        "UPDATE subtasks SET title = ?2, is_done = ?3, sort_order = ?4, completed_at = ?5,
            updated_at = ?6 WHERE id = ?1",
        params![
            row.id,
            row.title,
            row.is_done,
            row.sort_order,
            row.completed_at,
            row.updated_at
        ],
    )?;
    Ok(())
}

pub fn delete_subtask(conn: &Connection, id: &str) -> CoreResult<bool> {
    Ok(conn.execute("DELETE FROM subtasks WHERE id = ?1", [id])? > 0)
}

pub fn next_subtask_order(conn: &Connection, task_id: &str) -> CoreResult<f64> {
    let max: Option<f64> = conn.query_row(
        "SELECT MAX(sort_order) FROM subtasks WHERE task_id = ?1",
        [task_id],
        |r| r.get(0),
    )?;
    Ok(max.map_or(SORT_STEP, |m| m.max(0.0) + SORT_STEP))
}

pub fn load_reminders(conn: &Connection, task_id: &str) -> CoreResult<Vec<ReminderRow>> {
    let mut stmt = conn.prepare_cached(
        "SELECT id, trigger_at, offset_minutes, status, snoozed_until, fired_at, created_at, updated_at
         FROM reminders WHERE item_type = 'task' AND item_id = ?1 ORDER BY trigger_at, id",
    )?;
    let rows = stmt.query_map([task_id], |r| {
        Ok(ReminderRow {
            id: r.get(0)?,
            trigger_at: r.get(1)?,
            offset_minutes: r.get(2)?,
            status: r.get(3)?,
            snoozed_until: r.get(4)?,
            fired_at: r.get(5)?,
            created_at: r.get(6)?,
            updated_at: r.get(7)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub fn insert_reminder(conn: &Connection, task_id: &str, row: &ReminderRow) -> CoreResult<()> {
    conn.execute(
        "INSERT INTO reminders (id, item_type, item_id, trigger_at, offset_minutes, status,
            snoozed_until, fired_at, created_at, updated_at)
         VALUES (?1, 'task', ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            row.id,
            task_id,
            row.trigger_at,
            row.offset_minutes,
            row.status,
            row.snoozed_until,
            row.fired_at,
            row.created_at,
            row.updated_at
        ],
    )?;
    Ok(())
}

pub fn delete_open_reminders(conn: &Connection, task_id: &str) -> CoreResult<()> {
    conn.execute(
        "DELETE FROM reminders WHERE item_type = 'task' AND item_id = ?1
           AND status IN ('pending', 'snoozed')",
        [task_id],
    )?;
    Ok(())
}

pub fn new_reminder(trigger_at: String, offset_minutes: Option<i32>) -> ReminderRow {
    let now = now_utc_iso();
    ReminderRow {
        id: new_id(),
        trigger_at,
        offset_minutes,
        status: "pending".to_string(),
        snoozed_until: None,
        fired_at: None,
        created_at: now.clone(),
        updated_at: now,
    }
}

/// Setzt eine neue Position. Liegen die Nachbarn danach zu eng beieinander, wird die
/// gesamte Reihenfolge mit festem Abstand neu vergeben.
pub fn set_sort_order(conn: &Connection, id: &str, new_order: f64) -> CoreResult<()> {
    if !new_order.is_finite() {
        return Err(CoreError::validation(
            "new_sort_order",
            "Ungültige Position",
        ));
    }
    let changed = conn.execute(
        "UPDATE tasks SET sort_order = ?2, updated_at = ?3 WHERE id = ?1",
        params![id, new_order, now_utc_iso()],
    )?;
    if changed == 0 {
        return Err(CoreError::NotFound(format!("Aufgabe {id}")));
    }
    let crowded: bool = conn.query_row(
        "SELECT EXISTS (
            SELECT 1 FROM (
                SELECT sort_order - LAG(sort_order) OVER (ORDER BY sort_order, id) AS gap FROM tasks
            ) WHERE gap IS NOT NULL AND gap < ?1)",
        [MIN_SORT_GAP],
        |r| r.get(0),
    )?;
    if crowded {
        rebalance(conn)?;
    }
    Ok(())
}

fn rebalance(conn: &Connection) -> CoreResult<()> {
    let ids: Vec<String> = {
        let mut stmt = conn.prepare("SELECT id FROM tasks ORDER BY sort_order, id")?;
        let rows = stmt.query_map([], |r| r.get(0))?;
        rows.collect::<Result<_, _>>()?
    };
    let mut update = conn.prepare("UPDATE tasks SET sort_order = ?2 WHERE id = ?1")?;
    for (idx, id) in ids.iter().enumerate() {
        update.execute(params![id, (idx + 1) as f64 * SORT_STEP])?;
    }
    Ok(())
}

pub fn detail(conn: &Connection, id: &str) -> CoreResult<TaskDetail> {
    let row = require_row(conn, id)?;
    detail_from_row(conn, row)
}

pub fn detail_from_row(conn: &Connection, row: TaskRow) -> CoreResult<TaskDetail> {
    let category = match &row.category_id {
        Some(cid) => labels::category_by_id(conn, cid)?,
        None => None,
    };
    let recurrence = match &row.recurrence_rule_id {
        Some(rid) => match load_rule(conn, rid)? {
            Some(rule) => Some(RecurrenceDto {
                id: rule.id.clone(),
                spec: spec_from_rule(&rule)?,
                rrule_text: rule.rrule_text.clone(),
                anchor_mode: AnchorMode::parse(&rule.anchor_mode).unwrap_or_default(),
                timezone: rule.timezone.clone(),
                ends_at: rule.ends_at.clone(),
                max_occurrences: rule.max_occurrences,
                occurrence_count: rule.occurrence_count,
            }),
            None => None,
        },
        None => None,
    };
    let subtasks = load_subtasks(conn, &row.id)?
        .into_iter()
        .map(|s| SubtaskDto {
            id: s.id,
            task_id: s.task_id,
            title: s.title,
            is_done: s.is_done,
            sort_order: s.sort_order,
            completed_at: s.completed_at,
        })
        .collect();
    let reminders = load_reminders(conn, &row.id)?
        .into_iter()
        .map(|r| TaskReminderDto {
            id: r.id,
            trigger_at: r.trigger_at,
            offset_minutes: r.offset_minutes,
            status: r.status,
        })
        .collect();
    Ok(TaskDetail {
        tags: labels::tags_of(conn, ItemType::Task, &row.id)?,
        status: TaskStatus::parse(&row.status).unwrap_or(TaskStatus::Open),
        id: row.id,
        title: row.title,
        description_md: row.description_md,
        priority: row.priority,
        category,
        scheduled_date: row.scheduled_date,
        due_at: row.due_at,
        due_is_all_day: row.due_is_all_day,
        estimated_minutes: row.estimated_minutes,
        pinned: row.pinned,
        sort_order: row.sort_order,
        completed_at: row.completed_at,
        created_at: row.created_at,
        updated_at: row.updated_at,
        subtasks,
        reminders,
        recurrence,
    })
}

fn map_summary(row: &Row<'_>) -> rusqlite::Result<TaskSummary> {
    let status: String = row.get("status")?;
    let category_id: Option<String> = row.get("category_id")?;
    let category = match (&category_id, row.get::<_, Option<String>>("category_name")?) {
        (Some(id), Some(name)) => Some(CategoryRef {
            id: id.clone(),
            name,
            color: row.get("category_color")?,
        }),
        _ => None,
    };
    Ok(TaskSummary {
        id: row.get("id")?,
        title: row.get("title")?,
        status: TaskStatus::parse(&status).unwrap_or(TaskStatus::Open),
        priority: row.get("priority")?,
        category_id,
        category,
        tags: Vec::new(),
        scheduled_date: row.get("scheduled_date")?,
        due_at: row.get("due_at")?,
        due_is_all_day: row.get("due_is_all_day")?,
        pinned: row.get("pinned")?,
        sort_order: row.get("sort_order")?,
        is_recurring: row.get("is_recurring")?,
        has_description: row.get("has_description")?,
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
    let order = match filter.sort.unwrap_or_default() {
        TaskSort::Smart => {
            "CASE WHEN ?1 = 'closed' THEN t.completed_at END DESC,
             t.pinned DESC, t.priority DESC, t.due_at IS NULL, t.due_at, t.sort_order, t.id"
        }
        TaskSort::Manual => {
            "CASE WHEN ?1 = 'closed' THEN t.completed_at END DESC,
             t.pinned DESC, t.sort_order, t.id"
        }
    };
    let sql = format!(
        "SELECT t.id, t.title, t.status, t.priority, t.category_id, t.scheduled_date, t.due_at,
                t.due_is_all_day, t.pinned, t.sort_order,
                t.recurrence_rule_id IS NOT NULL AS is_recurring,
                length(t.description_md) > 0 AS has_description,
                t.completed_at, t.updated_at,
                c.name AS category_name, c.color AS category_color,
                COALESCE(s.done, 0) AS subtasks_done, COALESCE(s.total, 0) AS subtasks_total
         FROM tasks t
         LEFT JOIN categories c ON c.id = t.category_id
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
           AND (?5 IS NULL OR t.category_id = ?5)
           AND (?6 IS NULL OR EXISTS (
                SELECT 1 FROM item_tags it JOIN tags g ON g.id = it.tag_id
                WHERE it.item_type = 'task' AND it.item_id = t.id AND g.name = ?6 COLLATE NOCASE))
         ORDER BY {order}
         LIMIT ?4"
    );
    let mut stmt = conn.prepare_cached(&sql)?;
    let rows = stmt.query_map(
        params![
            scope,
            filter.scheduled_until,
            filter.due_before,
            filter.limit.unwrap_or(DEFAULT_LIMIT),
            filter.category_id,
            filter.tag.as_deref().map(|t| t.trim_start_matches('#')),
        ],
        map_summary,
    )?;
    let mut tasks: Vec<TaskSummary> = rows.collect::<Result<_, _>>()?;
    let mut tags = labels::tags_by_item(conn, ItemType::Task)?;
    for task in &mut tasks {
        task.tags = tags.remove(&task.id).unwrap_or_default();
    }
    Ok(tasks)
}

pub fn tag_names(tags: &[TagRef]) -> Vec<String> {
    tags.iter().map(|t| t.name.clone()).collect()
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

    #[test]
    fn filters_by_category_and_tag_and_attaches_labels() {
        let t = open_temp();
        t.db.write(|tx| {
            let a = insert(tx, "A", "open", None);
            let b = insert(tx, "B", "open", None);
            let work = labels::ensure_category(tx, "Arbeit")?;
            tx.execute(
                "UPDATE tasks SET category_id = ?2 WHERE id = ?1",
                params![a, work.id],
            )?;
            labels::set_item_tags(tx, ItemType::Task, &b, &["Eilig".to_string()])?;
            Ok(())
        })
        .unwrap();
        let by_tag =
            t.db.read(|c| {
                list(
                    c,
                    &TaskFilter {
                        tag: Some("#eilig".into()),
                        ..Default::default()
                    },
                )
            })
            .unwrap();
        assert_eq!(by_tag.len(), 1);
        assert_eq!(by_tag[0].title, "B");
        assert_eq!(by_tag[0].tags[0].name, "Eilig");

        let all = t.db.read(|c| list(c, &TaskFilter::default())).unwrap();
        let a = all.iter().find(|x| x.title == "A").unwrap();
        assert_eq!(a.category.as_ref().unwrap().name, "Arbeit");
        let work_id = a.category_id.clone();
        let by_cat =
            t.db.read(|c| {
                list(
                    c,
                    &TaskFilter {
                        category_id: work_id,
                        ..Default::default()
                    },
                )
            })
            .unwrap();
        assert_eq!(by_cat.len(), 1);
    }

    #[test]
    fn manual_sort_ignores_priority_and_rebalances_crowded_orders() {
        let t = open_temp();
        let (a, b) =
            t.db.write(|tx| {
                let a = insert(tx, "A", "open", None);
                let b = insert(tx, "B", "open", None);
                tx.execute(
                    "UPDATE tasks SET priority = 3, sort_order = 2000 WHERE id = ?1",
                    [&a],
                )?;
                tx.execute("UPDATE tasks SET sort_order = 1000 WHERE id = ?1", [&b])?;
                Ok((a, b))
            })
            .unwrap();
        let titles = |sort| {
            t.db.read(|c| {
                list(
                    c,
                    &TaskFilter {
                        sort: Some(sort),
                        ..Default::default()
                    },
                )
            })
            .unwrap()
            .into_iter()
            .map(|x| x.title)
            .collect::<Vec<_>>()
        };
        assert_eq!(titles(TaskSort::Smart), ["A", "B"]);
        assert_eq!(titles(TaskSort::Manual), ["B", "A"]);

        t.db.write(|tx| set_sort_order(tx, &a, 1000.0 + 1e-9))
            .unwrap();
        let orders: Vec<f64> =
            t.db.read(|c| {
                Ok(list(c, &TaskFilter::default())?
                    .into_iter()
                    .map(|x| x.sort_order)
                    .collect())
            })
            .unwrap();
        let min_gap = (orders[0] - orders[1]).abs();
        assert!(min_gap >= 1.0, "Reihenfolge wurde neu verteilt: {orders:?}");
        assert_eq!(titles(TaskSort::Manual), ["B", "A"]);
        assert!(b != a);
    }
}
