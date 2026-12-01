import { m } from "../../i18n/index.svelte";

export function reminderLabel(minutes: number): string {
  if (minutes === 0) return m.cal_reminder_at_start();
  if (minutes % 1440 === 0) return m.cal_reminder_days({ days: minutes / 1440 });
  if (minutes % 60 === 0) return m.cal_reminder_hours({ hours: minutes / 60 });
  return m.reminder_minutes_before({ minutes });
}

/** CSS-Variable für die Terminfarbe; ohne Farbe gilt die Akzentfarbe. */
export function eventColorStyle(color: string | null | undefined): string {
  return `--ev: ${color ?? "var(--color-accent)"}`;
}

export const EVENT_SURFACE =
  "border-l-[3px] border-[var(--ev)] bg-[color-mix(in_srgb,var(--ev)_16%,var(--color-surface))] text-fg";
