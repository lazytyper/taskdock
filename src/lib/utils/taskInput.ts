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
    reminder_date: null,
    reminder_time: null,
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

/** Offene absolute Erinnerung (`offset_minutes = null`) als lokales Datum + Uhrzeit. */
export function absoluteReminderOf(
  task: Pick<TaskDetail, "reminders">,
): { date: string; time: string } | null {
  const rem = task.reminders.find(
    (r) => (r.status === "pending" || r.status === "snoozed") && r.offset_minutes == null,
  );
  if (!rem) return null;
  const at = new Date(rem.trigger_at);
  return {
    date: toLocalDateString(at),
    time: `${pad2(at.getHours())}:${pad2(at.getMinutes())}`,
  };
}

/** Vollständiger Zustand für `update_task` aus dem aktuellen Detailstand. */
export function inputFromDetail(task: TaskDetail): UpsertTaskInput {
  const absolute = absoluteReminderOf(task);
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
    reminder_date: absolute?.date ?? null,
    reminder_time: absolute?.time ?? null,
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

export const RECURRENCE_PRESETS = [
  "none",
  "hourly",
  "daily",
  "weekdays",
  "weekly",
  "biweekly",
  "monthly",
  "yearly",
  "manual",
] as const;
export type RecurrencePreset = (typeof RECURRENCE_PRESETS)[number];

/** Einheiten für die manuelle Intervall-Eingabe (entspricht `RecurrenceFrequency`). */
export const RECURRENCE_UNITS = ["hourly", "daily", "weekly", "monthly", "yearly"] as const;
export type RecurrenceUnit = (typeof RECURRENCE_UNITS)[number];

/** RFC-Wochentage ab Montag (wie Event-Editor). */
export const TASK_WEEKDAY_CODES = ["MO", "TU", "WE", "TH", "FR", "SA", "SU"] as const;
export type TaskWeekdayCode = (typeof TASK_WEEKDAY_CODES)[number];

export function weekdayCodeOfDate(date: string | null, now = new Date()): TaskWeekdayCode {
  const day = date ? new Date(`${date}T12:00:00`) : now;
  return TASK_WEEKDAY_CODES[(day.getDay() + 6) % 7] ?? "MO";
}

export function recurrenceFromManual(
  unit: RecurrenceUnit,
  interval: number,
  date: string | null,
  weekdays: TaskWeekdayCode[] = [],
): RecurrenceInput {
  const safeInterval = Number.isFinite(interval) && interval >= 1 ? Math.floor(interval) : 1;
  const weekday = weekdays[0] ?? weekdayCodeOfDate(date);
  const weeklyDays = weekdays.length > 0 ? [...weekdays] : [weekday];
  const spec: RecurrenceSpec =
    unit === "weekly"
      ? { frequency: "weekly", interval: safeInterval, by_weekday: weeklyDays, by_monthday: null }
      : { frequency: unit, interval: safeInterval, by_weekday: [], by_monthday: null };
  return { spec, anchor_mode: "schedule", ends_at: null, max_occurrences: null };
}

export function recurrenceFromPreset(
  preset: RecurrencePreset,
  date: string | null,
  weekdays: TaskWeekdayCode[] = [],
): RecurrenceInput | null {
  if (preset === "none" || preset === "manual") return null;
  if (preset === "hourly") return recurrenceFromManual("hourly", 1, date, weekdays);
  if (preset === "daily") return recurrenceFromManual("daily", 1, date, weekdays);
  if (preset === "weekdays") {
    return {
      spec: {
        frequency: "weekly",
        interval: 1,
        by_weekday: ["MO", "TU", "WE", "TH", "FR"],
        by_monthday: null,
      },
      anchor_mode: "schedule",
      ends_at: null,
      max_occurrences: null,
    };
  }
  if (preset === "weekly") return recurrenceFromManual("weekly", 1, date, weekdays);
  if (preset === "biweekly") return recurrenceFromManual("weekly", 2, date, weekdays);
  if (preset === "monthly") return recurrenceFromManual("monthly", 1, date, weekdays);
  return recurrenceFromManual("yearly", 1, date, weekdays);
}

/** Ordnet eine bestehende Regel einer Voreinstellung zu (oder `null` → manuell). */
export function presetOfRecurrence(rule: RecurrenceInput | null, date: string | null): RecurrencePreset | null {
  if (!rule) return "none";
  const sameSpec = (preset: RecurrencePreset) => {
    if (preset === "none" || preset === "manual") return false;
    const weekdays = (rule.spec.by_weekday ?? []) as TaskWeekdayCode[];
    const candidate = recurrenceFromPreset(preset, date, weekdays);
    return (
      candidate !== null &&
      JSON.stringify(candidate.spec) === JSON.stringify(rule.spec) &&
      candidate.anchor_mode === rule.anchor_mode
    );
  };
  return RECURRENCE_PRESETS.find((p) => sameSpec(p)) ?? null;
}

/** Unit aus einer bestehenden Regel für die manuelle Eingabe. */
export function unitOfRecurrence(rule: RecurrenceInput | null): RecurrenceUnit {
  const freq = rule?.spec.frequency;
  return freq && (RECURRENCE_UNITS as readonly string[]).includes(freq) ? (freq as RecurrenceUnit) : "daily";
}

export function todayString(now = new Date()): string {
  return toLocalDateString(now);
}
