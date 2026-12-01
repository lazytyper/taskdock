import type { WeekStart } from "../bindings";
import { addDays, buildMonthGrid, startOfLocalDay } from "./dates";

export const CALENDAR_MODES = ["day", "week", "month", "list"] as const;
export type CalendarMode = (typeof CALENDAR_MODES)[number];

/** Länge des Zeitfensters der chronologischen Liste in Tagen. */
export const LIST_WINDOW_DAYS = 30;

export interface VisibleRange {
  /** Erster sichtbarer Tag (lokal, 00:00). */
  start: Date;
  /** Exklusives Ende (lokal, 00:00 des Folgetags). */
  end: Date;
  days: Date[];
}

export function startOfWeek(d: Date, weekStart: WeekStart): Date {
  const first = weekStart === "monday" ? 1 : 0;
  const lead = (d.getDay() - first + 7) % 7;
  return addDays(startOfLocalDay(d), -lead);
}

export function visibleRange(mode: CalendarMode, anchor: Date, weekStart: WeekStart): VisibleRange {
  const day = startOfLocalDay(anchor);
  let days: Date[];
  switch (mode) {
    case "day":
      days = [day];
      break;
    case "week": {
      const first = startOfWeek(day, weekStart);
      days = Array.from({ length: 7 }, (_, i) => addDays(first, i));
      break;
    }
    case "month":
      days = buildMonthGrid(day.getFullYear(), day.getMonth(), weekStart, new Date()).map((g) => g.date);
      break;
    case "list":
      days = Array.from({ length: LIST_WINDOW_DAYS }, (_, i) => addDays(day, i));
      break;
  }
  return { start: days[0]!, end: addDays(days[days.length - 1]!, 1), days };
}

/** Springt um eine Ansicht-Einheit vor/zurück; Monatssprünge bleiben im Zielmonat (31. → 28./29./30.). */
export function shiftAnchor(mode: CalendarMode, anchor: Date, delta: number): Date {
  const day = startOfLocalDay(anchor);
  switch (mode) {
    case "day":
      return addDays(day, delta);
    case "week":
      return addDays(day, 7 * delta);
    case "list":
      return addDays(day, LIST_WINDOW_DAYS * delta);
    case "month": {
      const target = new Date(day.getFullYear(), day.getMonth() + delta, 1);
      const lastDay = new Date(target.getFullYear(), target.getMonth() + 1, 0).getDate();
      target.setDate(Math.min(day.getDate(), lastDay));
      return target;
    }
  }
}

/** ISO-8601-Kalenderwoche (Montag als Wochenanfang). */
export function isoWeek(d: Date): number {
  const date = new Date(Date.UTC(d.getFullYear(), d.getMonth(), d.getDate()));
  const dayNum = date.getUTCDay() || 7;
  date.setUTCDate(date.getUTCDate() + 4 - dayNum);
  const yearStart = new Date(Date.UTC(date.getUTCFullYear(), 0, 1));
  return Math.ceil(((date.getTime() - yearStart.getTime()) / 86_400_000 + 1) / 7);
}
