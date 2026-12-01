import type { RecurrenceSpec } from "../bindings";
import { toLocalDateString } from "./dates";
import type { RecurrenceInput, TaskDetail, UpsertTaskInput } from "./taskTypes";

export function browserTimeZone(): string {
  return Intl.DateTimeFormat().resolvedOptions().timeZone || "Europe/Berlin";
}

export function emptyTaskInput(title: string): UpsertTaskInput {
  return {
    title,
    description_md: null,
    priority: null,
    category_name: null,
    tags: [],
    scheduled_date: null,
    due_time: null,
    estimated_minutes: null,
    pinned: false,
    reminder_offsets: [],
    recurrence: null,
    timezone: browserTimeZone(),
  };
}

const pad2 = (n: number) => String(n).padStart(2, "0");

/** Lokale Uhrzeit `HH:MM` der Fälligkeit, sofern die Aufgabe eine Uhrzeit hat. */
export function dueTimeOf(task: Pick<TaskDetail, "due_at" | "due_is_all_day">): string | null {
  if (!task.due_at || task.due_is_all_day) return null;
  const at = new Date(task.due_at);
  return `${pad2(at.getHours())}:${pad2(at.getMinutes())}`;
}

/** Offene Erinnerungen als Vorlaufzeit in Minuten (positiv = vor der Fälligkeit). */
export function reminderOffsetsOf(task: Pick<TaskDetail, "reminders">): number[] {
  return task.reminders
    .filter((r) => (r.status === "pending" || r.status === "snoozed") && r.offset_minutes != null && r.offset_minutes <= 0)
    .map((r) => Math.abs(r.offset_minutes as number));
}

/** Vollständiger Zustand für `update_task` aus dem aktuellen Detailstand. */
export function inputFromDetail(task: TaskDetail): UpsertTaskInput {
  return {
    title: task.title,
    description_md: task.description_md || null,
    priority: task.priority || null,
    category_name: task.category?.name ?? null,
    tags: task.tags.map((t) => t.name),
    scheduled_date: task.scheduled_date,
    due_time: dueTimeOf(task),
    estimated_minutes: task.estimated_minutes,
    pinned: task.pinned,
    reminder_offsets: reminderOffsetsOf(task),
    recurrence: task.recurrence
      ? {
          spec: task.recurrence.spec,
          anchor_mode: task.recurrence.anchor_mode,
          ends_at: task.recurrence.ends_at,
          max_occurrences: task.recurrence.max_occurrences,
        }
      : null,
    timezone: browserTimeZone(),
  };
}

export const RECURRENCE_PRESETS = ["none", "daily", "weekdays", "weekly", "biweekly", "monthly", "yearly"] as const;
export type RecurrencePreset = (typeof RECURRENCE_PRESETS)[number];

const WEEKDAY_CODES = ["SU", "MO", "TU", "WE", "TH", "FR", "SA"];

export function recurrenceFromPreset(preset: RecurrencePreset, date: string | null): RecurrenceInput | null {
  if (preset === "none") return null;
  const day = date ? new Date(`${date}T12:00:00`) : new Date();
  const weekday = WEEKDAY_CODES[day.getDay()] ?? "MO";
  const spec: RecurrenceSpec =
    preset === "daily"
      ? { frequency: "daily", interval: 1, by_weekday: [], by_monthday: null }
      : preset === "weekdays"
        ? { frequency: "weekly", interval: 1, by_weekday: ["MO", "TU", "WE", "TH", "FR"], by_monthday: null }
        : preset === "weekly"
          ? { frequency: "weekly", interval: 1, by_weekday: [weekday], by_monthday: null }
          : preset === "biweekly"
            ? { frequency: "weekly", interval: 2, by_weekday: [weekday], by_monthday: null }
            : preset === "monthly"
              ? { frequency: "monthly", interval: 1, by_weekday: [], by_monthday: null }
              : { frequency: "yearly", interval: 1, by_weekday: [], by_monthday: null };
  return { spec, anchor_mode: "schedule", ends_at: null, max_occurrences: null };
}

/** Ordnet eine bestehende Regel einer Voreinstellung zu (oder `null` für individuelle Regeln). */
export function presetOfRecurrence(rule: RecurrenceInput | null, date: string | null): RecurrencePreset | null {
  if (!rule) return "none";
  const sameSpec = (preset: RecurrencePreset) => {
    const candidate = recurrenceFromPreset(preset, date);
    return (
      candidate !== null &&
      JSON.stringify(candidate.spec) === JSON.stringify(rule.spec) &&
      candidate.anchor_mode === rule.anchor_mode
    );
  };
  return RECURRENCE_PRESETS.find((p) => p !== "none" && sameSpec(p)) ?? null;
}

export function todayString(now = new Date()): string {
  return toLocalDateString(now);
}
