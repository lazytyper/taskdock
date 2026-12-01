import type { WeekStart } from "../bindings";

const pad = (n: number, len = 2) => String(Math.abs(n)).padStart(len, "0");

/** Lokaler Kalendertag als `YYYY-MM-DD`. */
export function toLocalDateString(d: Date): string {
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
}

/** RFC-3339-Zeitstempel mit lokalem Offset, z. B. `2026-12-01T14:11:00+01:00`. */
export function toLocalIsoWithOffset(d: Date): string {
  const offsetMin = -d.getTimezoneOffset();
  const sign = offsetMin >= 0 ? "+" : "-";
  const time = `${pad(d.getHours())}:${pad(d.getMinutes())}:${pad(d.getSeconds())}`;
  return `${toLocalDateString(d)}T${time}${sign}${pad(Math.trunc(offsetMin / 60))}:${pad(offsetMin % 60)}`;
}

/** UTC-ISO mit Millisekunden und `Z` (Speicherformat des Backends). */
export function toUtcIso(d: Date): string {
  return d.toISOString();
}

export function startOfLocalDay(d: Date): Date {
  return new Date(d.getFullYear(), d.getMonth(), d.getDate());
}

export function addDays(d: Date, days: number): Date {
  const r = new Date(d);
  r.setDate(r.getDate() + days);
  return r;
}

export interface MonthGridDay {
  date: Date;
  inMonth: boolean;
  isToday: boolean;
}

/**
 * Liefert 6 Wochen × 7 Tage für die Monatsansicht, beginnend mit dem
 * konfigurierten Wochentag.
 */
export function buildMonthGrid(year: number, month: number, weekStart: WeekStart, today: Date): MonthGridDay[] {
  const first = new Date(year, month, 1);
  const startDow = weekStart === "monday" ? 1 : 0;
  const lead = (first.getDay() - startDow + 7) % 7;
  const gridStart = addDays(first, -lead);
  const todayKey = toLocalDateString(today);
  return Array.from({ length: 42 }, (_, i) => {
    const date = addDays(gridStart, i);
    return {
      date,
      inMonth: date.getMonth() === month,
      isToday: toLocalDateString(date) === todayKey,
    };
  });
}
