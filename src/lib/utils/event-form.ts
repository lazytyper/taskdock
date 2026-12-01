import type { EventSummary, UpsertEventInput_Deserialize as UpsertEventInput } from "../bindings";
import type { TimeRange } from "./calendar-layout";
import { addDays, startOfLocalDay, toLocalDateString } from "./dates";
import { draftToRrule, rruleToDraft, type RecurrenceDraft } from "./rrule-form";

export interface EventForm {
  title: string;
  allDay: boolean;
  /** `YYYY-MM-DD` */
  startDate: string;
  /** `HH:MM` */
  startTime: string;
  endDate: string;
  endTime: string;
  location: string;
  description: string;
  color: string | null;
  reminder: number | null;
  recurrence: RecurrenceDraft;
  categoryId: string | null;
  /** Tag-Namen (ohne `#`). */
  tags: string[];
}

export const REMINDER_PRESETS = [0, 5, 10, 15, 30, 60, 120, 1440, 2880] as const;

export const EVENT_COLORS = ["#2563EB", "#7C3AED", "#DB2777", "#DC2626", "#EA580C", "#CA8A04", "#16A34A", "#0D9488"] as const;

const pad = (n: number) => String(n).padStart(2, "0");
const timeOf = (d: Date) => `${pad(d.getHours())}:${pad(d.getMinutes())}`;

export function browserTimeZone(): string {
  return Intl.DateTimeFormat().resolvedOptions().timeZone || "UTC";
}

export function parseLocal(date: string, time: string): Date | null {
  const d = /^(\d{4})-(\d{2})-(\d{2})$/.exec(date);
  const t = /^(\d{2}):(\d{2})$/.exec(time || "00:00");
  if (!d || !t) return null;
  const result = new Date(Number(d[1]), Number(d[2]) - 1, Number(d[3]), Number(t[1]), Number(t[2]));
  return Number.isNaN(result.getTime()) ? null : result;
}

export function formFromRange(range: TimeRange, allDay: boolean): EventForm {
  const start = new Date(range.start_at);
  const end = new Date(range.end_at);
  const lastDay = allDay ? addDays(startOfLocalDay(end), -1) : end;
  return {
    title: "",
    allDay,
    startDate: toLocalDateString(start),
    startTime: allDay ? "09:00" : timeOf(start),
    endDate: toLocalDateString(allDay && lastDay < start ? start : lastDay),
    endTime: allDay ? "10:00" : timeOf(end),
    location: "",
    description: "",
    color: null,
    reminder: null,
    recurrence: rruleToDraft(null),
    categoryId: null,
    tags: [],
  };
}

export function formFromSummary(event: EventSummary): EventForm {
  const form = formFromRange(event, event.is_all_day);
  return {
    ...form,
    title: event.title,
    location: event.location,
    description: event.description_md,
    color: event.color ?? null,
    reminder: event.reminder_minutes ?? null,
    recurrence: rruleToDraft(event.recurrence_rrule),
    categoryId: event.category_id ?? null,
    tags: event.tags.map((t) => t.name),
  };
}

export type FormProblem = "title" | "start" | "end" | "order";

export interface InputContext {
  timezone: string;
  status?: EventSummary["status"];
  /** Nur senden, wenn der Nutzer die Wiederholung geändert hat (sonst bleibt sie unverändert). */
  recurrenceDirty: boolean;
}

export type FormResult = { ok: true; input: UpsertEventInput; range: TimeRange } | { ok: false; problem: FormProblem };

export function formToInput(form: EventForm, ctx: InputContext): FormResult {
  const title = form.title.trim();
  if (!title) return { ok: false, problem: "title" };
  const start = parseLocal(form.startDate, form.allDay ? "00:00" : form.startTime);
  if (!start) return { ok: false, problem: "start" };
  let end: Date | null;
  if (form.allDay) {
    const last = parseLocal(form.endDate || form.startDate, "00:00");
    end = last ? addDays(last, 1) : null;
  } else {
    end = parseLocal(form.endDate || form.startDate, form.endTime);
  }
  if (!end) return { ok: false, problem: "end" };
  if (end < start || (form.allDay && end <= start)) return { ok: false, problem: "order" };

  const range = { start_at: start.toISOString(), end_at: end.toISOString() };
  const rule = draftToRrule(form.recurrence, start);
  return {
    ok: true,
    range,
    input: {
      title,
      description_md: form.description,
      location: form.location.trim(),
      category_id: form.categoryId,
      color: form.color,
      ...range,
      is_all_day: form.allDay,
      timezone: ctx.timezone,
      status: ctx.status ?? null,
      reminder_minutes: form.reminder,
      recurrence_rrule: ctx.recurrenceDirty ? (rule ?? "") : null,
      tags: form.tags,
    },
  };
}

/** Vorbelegung für „Ganztägig“ ein-/ausschalten: behält Tage und setzt sinnvolle Uhrzeiten. */
export function toggleAllDay(form: EventForm, allDay: boolean): EventForm {
  if (allDay === form.allDay) return form;
  if (allDay) return { ...form, allDay };
  return { ...form, allDay, startTime: "09:00", endTime: "10:00", endDate: form.startDate };
}

/** Vollständige Eingabe aus einem bestehenden Termin mit neuem Zeitraum (Drag-and-drop, Größenänderung). */
export function inputFromSummary(event: EventSummary, range: TimeRange): UpsertEventInput {
  return {
    title: event.title,
    description_md: event.description_md,
    location: event.location,
    category_id: event.category_id ?? null,
    color: event.color ?? null,
    ...range,
    is_all_day: event.is_all_day,
    timezone: event.timezone,
    status: event.status,
    reminder_minutes: event.reminder_minutes ?? null,
    recurrence_rrule: null,
    tags: null,
  };
}
