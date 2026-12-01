//! Undo/Redo für Aufgaben auf Basis vollständiger Zustands-Schnappschüsse.
//!
//! Jede schreibende Operation hält den Zustand der betroffenen Aufgaben (inkl.
//! Unteraufgaben, Tags, Erinnerungen, Wiederholungsregel) vor und nach der Änderung fest.
//! Rückgängig/Wiederholen stellt diese Zustände wieder her – unabhängig davon, wie viele
//! Tabellen die Operation berührt hat.

use rusqlite::Connection;

use crate::core::models::ItemType;
use crate::db::{labels, tasks_repo as repo};
use crate::error::CoreResult;

const MAX_ENTRIES: usize = 100;

#[derive(Debug, Clone, PartialEq)]
pub struct TaskSnapshot {
    task: repo::TaskRow,
    rule: Option<repo::RuleRow>,
    subtasks: Vec<repo::SubtaskRow>,
    tags: Vec<String>,
    reminders: Vec<repo::ReminderRow>,
}

#[derive(Debug, Clone)]
struct Change {
    task_id: String,
    before: Option<TaskSnapshot>,
    after: Option<TaskSnapshot>,
}

#[derive(Debug, Clone)]
pub struct UndoEntry {
    pub label: String,
    changes: Vec<Change>,
}

impl UndoEntry {
    pub fn task_ids(&self) -> Vec<String> {
        self.changes.iter().map(|c| c.task_id.clone()).collect()
    }
}

#[derive(Debug, Default)]
pub struct UndoStack {
    undo: Vec<UndoEntry>,
    redo: Vec<UndoEntry>,
}

impl UndoStack {
    pub fn record(&mut self, entry: UndoEntry) {
        self.redo.clear();
        self.undo.push(entry);
        if self.undo.len() > MAX_ENTRIES {
            self.undo.remove(0);
        }
    }

    pub fn pop_undo(&mut self) -> Option<UndoEntry> {
        self.undo.pop()
    }

    pub fn pop_redo(&mut self) -> Option<UndoEntry> {
        self.redo.pop()
    }

    pub fn push_redo(&mut self, entry: UndoEntry) {
        self.redo.push(entry);
    }

    pub fn push_undo(&mut self, entry: UndoEntry) {
        self.undo.push(entry);
    }

    pub fn undo_label(&self) -> Option<&str> {
        self.undo.last().map(|e| e.label.as_str())
    }

    pub fn redo_label(&self) -> Option<&str> {
        self.redo.last().map(|e| e.label.as_str())
    }
}

pub fn capture(conn: &Connection, id: &str) -> CoreResult<Option<TaskSnapshot>> {
    let Some(task) = repo::load_row(conn, id)? else {
        return Ok(None);
    };
    let rule = match &task.recurrence_rule_id {
        Some(rid) => repo::load_rule(conn, rid)?,
        None => None,
    };
    let tags = labels::tags_of(conn, ItemType::Task, id)?
        .into_iter()
        .map(|t| t.name)
        .collect();
    Ok(Some(TaskSnapshot {
        subtasks: repo::load_subtasks(conn, id)?,
        reminders: repo::load_reminders(conn, id)?,
        task,
        rule,
        tags,
    }))
}

fn restore(conn: &Connection, snap: &TaskSnapshot) -> CoreResult<()> {
    let previous_rule = repo::load_row(conn, &snap.task.id)?.and_then(|r| r.recurrence_rule_id);
    if let Some(rule) = &snap.rule {
        repo::upsert_rule(conn, rule)?;
    }
    let mut task = snap.task.clone();
    if let Some(cid) = &task.category_id {
        if labels::category_by_id(conn, cid)?.is_none() {
            task.category_id = None;
        }
    }
    if repo::load_row(conn, &task.id)?.is_some() {
        conn.execute("DELETE FROM subtasks WHERE task_id = ?1", [&task.id])?;
        conn.execute(
            "DELETE FROM reminders WHERE item_type = 'task' AND item_id = ?1",
            [&task.id],
        )?;
        repo::update_row(conn, &task)?;
    } else {
        repo::insert_row(conn, &task)?;
    }
    for sub in &snap.subtasks {
        repo::insert_subtask(conn, sub)?;
    }
    for reminder in &snap.reminders {
        repo::insert_reminder(conn, &task.id, reminder)?;
    }
    labels::set_item_tags(conn, ItemType::Task, &task.id, &snap.tags)?;
    if let Some(old) = previous_rule {
        if task.recurrence_rule_id.as_deref() != Some(old.as_str()) {
            repo::delete_rule_if_orphan(conn, &old)?;
        }
    }
    Ok(())
}

fn remove(conn: &Connection, id: &str) -> CoreResult<()> {
    let rule_id = repo::load_row(conn, id)?.and_then(|r| r.recurrence_rule_id);
    repo::delete_row(conn, id)?;
    if let Some(rid) = rule_id {
        repo::delete_rule_if_orphan(conn, &rid)?;
    }
    Ok(())
}

fn apply(conn: &Connection, id: &str, state: &Option<TaskSnapshot>) -> CoreResult<()> {
    match state {
        Some(snap) => restore(conn, snap),
        None => remove(conn, id),
    }
}

/// Bildet den Eintrag aus Vorher-Zuständen und liest die Nachher-Zustände aus der DB.
pub struct Recorder {
    before: Vec<(String, Option<TaskSnapshot>)>,
}

impl Recorder {
    pub fn begin(conn: &Connection, ids: &[String]) -> CoreResult<Self> {
        let mut before = Vec::new();
        for id in ids {
            before.push((id.clone(), capture(conn, id)?));
        }
        Ok(Self { before })
    }

    /// Weitere Aufgaben, die die Operation neu anlegt (Vorher-Zustand: nicht vorhanden).
    pub fn created(&mut self, id: &str) {
        if !self.before.iter().any(|(i, _)| i == id) {
            self.before.push((id.to_string(), None));
        }
    }

    /// `None`, wenn die Operation nichts verändert hat.
    pub fn finish(self, conn: &Connection, label: &str) -> CoreResult<Option<UndoEntry>> {
        let mut changes = Vec::new();
        for (task_id, before) in self.before {
            let after = capture(conn, &task_id)?;
            if before != after {
                changes.push(Change {
                    task_id,
                    before,
                    after,
                });
            }
        }
        Ok((!changes.is_empty()).then(|| UndoEntry {
            label: label.to_string(),
            changes,
        }))
    }
}

pub fn undo_entry(conn: &Connection, entry: &UndoEntry) -> CoreResult<()> {
    for change in entry.changes.iter().rev() {
        apply(conn, &change.task_id, &change.before)?;
    }
    Ok(())
}

pub fn redo_entry(conn: &Connection, entry: &UndoEntry) -> CoreResult<()> {
    for change in &entry.changes {
        apply(conn, &change.task_id, &change.after)?;
    }
    Ok(())
}
