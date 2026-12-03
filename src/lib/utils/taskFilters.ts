import type { WeekStart } from "../bindings";
import type { TaskSummary } from "./taskTypes";
import { addDays, startOfLocalDay, toLocalDateString } from "./dates";

export const TASK_FILTERS = ["all", "today", "tomorrow", "week", "overdue", "no_date", "high", "done"] as const;
export type TaskFilterId = (typeof TASK_FILTERS)[number];

type DatedTask = Pick<TaskSummary, "scheduled_date" | "due_at" | "due_is_all_day" | "status">;

export function isClosed(task: Pick<TaskSummary, "status">): boolean {
  return task.status === "done" || task.status === "canceled";
}

/** Lokaler Kalendertag der Erledigung (`completed_at`), sonst `null`. */
export function completedDay(task: Pick<TaskSummary, "completed_at">): string | null {
  if (!task.completed_at) return null;
  return toLocalDateString(new Date(task.completed_at));
}

/** Erledigt/abgebrochen an dem angegebenen lokalen Kalendertag. */
export function isCompletedOnDay(
  task: Pick<TaskSummary, "status" | "completed_at">,
  day: string,
): boolean {
  return isClosed(task) && completedDay(task) === day;
}

/** Maßgeblicher lokaler Kalendertag einer Aufgabe: geplanter Tag, sonst Tag der Fälligkeit. */
export function taskDay(task: Pick<TaskSummary, "scheduled_date" | "due_at">): string | null {
  if (task.scheduled_date) return task.scheduled_date;
  if (task.due_at) return toLocalDateString(new Date(task.due_at));
  return null;
}

/** Offene Aufgaben mit abgelaufener Uhrzeit bzw. einem Tag vor heute sind überfällig. */
export function isOverdue(task: DatedTask, now: Date): boolean {
  if (isClosed(task)) return false;
  if (task.due_at && !task.due_is_all_day) return new Date(task.due_at).getTime() < now.getTime();
  const day = taskDay(task);
  return day !== null && day < toLocalDateString(now);
}

/** Letzter Tag der laufenden Kalenderwoche (inklusive). */
export function endOfWeek(now: Date, weekStart: WeekStart): Date {
  const startDow = weekStart === "monday" ? 1 : 0;
  const daysSinceStart = (now.getDay() - startDow + 7) % 7;
  return addDays(startOfLocalDay(now), 6 - daysSinceStart);
}

export function matchesFilter(task: TaskSummary, filter: TaskFilterId, now: Date, weekStart: WeekStart): boolean {
  if (filter === "done") return isClosed(task);
  if (isClosed(task)) return false;
  const day = taskDay(task);
  const today = toLocalDateString(now);
  switch (filter) {
    case "all":
      return true;
    case "today":
      return day === today;
    case "tomorrow":
      return day === toLocalDateString(addDays(now, 1));
    case "week":
      return day !== null && day >= today && day <= toLocalDateString(endOfWeek(now, weekStart));
    case "overdue":
      return isOverdue(task, now);
    case "no_date":
      return day === null;
    case "high":
      return task.priority === 3;
  }
}

export function filterTasks(
  tasks: TaskSummary[],
  filter: TaskFilterId,
  now: Date,
  weekStart: WeekStart,
): TaskSummary[] {
  const matching = tasks.filter((task) => matchesFilter(task, filter, now, weekStart));
  if (filter === "done") {
    return matching.sort((a, b) => (b.completed_at ?? "").localeCompare(a.completed_at ?? ""));
  }
  return matching;
}

export function countByFilter(
  tasks: TaskSummary[],
  now: Date,
  weekStart: WeekStart,
): Record<TaskFilterId, number> {
  const counts = Object.fromEntries(TASK_FILTERS.map((f) => [f, 0])) as Record<TaskFilterId, number>;
  for (const task of tasks) {
    for (const filter of TASK_FILTERS) {
      if (matchesFilter(task, filter, now, weekStart)) counts[filter] += 1;
    }
  }
  return counts;
}
