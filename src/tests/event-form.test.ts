import { describe, expect, it } from "vitest";
import type { EventSummary } from "../lib/bindings";
import { formFromRange, formFromSummary, formToInput, toggleAllDay, type EventForm } from "../lib/utils/event-form";
import { allDayRange } from "../lib/utils/calendar-layout";
import { emptyRecurrence } from "../lib/utils/rrule-form";

const ctx = { timezone: "Europe/Berlin", recurrenceDirty: false };

function base(over: Partial<EventForm> = {}): EventForm {
  return {
    ...formFromRange({ start_at: new Date(2026, 5, 10, 9).toISOString(), end_at: new Date(2026, 5, 10, 10).toISOString() }, false),
    title: "Test",
    ...over,
  };
}

describe("formToInput", () => {
  it("wandelt lokale Eingaben in UTC-Zeitstempel", () => {
    const r = formToInput(base({ location: "  Raum 1 ", reminder: 15, color: "#2563EB" }), ctx);
    expect(r.ok).toBe(true);
    if (!r.ok) return;
    expect(new Date(r.input.start_at)).toEqual(new Date(2026, 5, 10, 9));
    expect(new Date(r.input.end_at)).toEqual(new Date(2026, 5, 10, 10));
    expect(r.input).toMatchObject({ title: "Test", location: "Raum 1", reminder_minutes: 15, timezone: "Europe/Berlin", recurrence_rrule: null });
  });

  it("sendet Kategorie und Tags aus dem Formular", () => {
    const r = formToInput(base({ categoryId: "c1", tags: ["team", "wöchentlich"] }), ctx);
    expect(r).toMatchObject({ ok: true, input: { category_id: "c1", tags: ["team", "wöchentlich"] } });
  });

  it("verlangt Titel und gültige Reihenfolge", () => {
    expect(formToInput(base({ title: "  " }), ctx)).toEqual({ ok: false, problem: "title" });
    expect(formToInput(base({ endTime: "08:00" }), ctx)).toEqual({ ok: false, problem: "order" });
    expect(formToInput(base({ startDate: "" }), ctx)).toEqual({ ok: false, problem: "start" });
  });

  it("macht das Ende ganztägiger Termine exklusiv", () => {
    const form = base({ allDay: true, startDate: "2026-06-10", endDate: "2026-06-12" });
    const r = formToInput(form, ctx);
    if (!r.ok) throw new Error("ungültig");
    expect(new Date(r.input.start_at)).toEqual(new Date(2026, 5, 10));
    expect(new Date(r.input.end_at)).toEqual(new Date(2026, 5, 13));
    expect(r.input.is_all_day).toBe(true);
  });

  it("sendet die Wiederholung nur bei Änderung; leer entfernt sie", () => {
    const form = base({ recurrence: { ...emptyRecurrence(), freq: "daily" } });
    expect(formToInput(form, ctx)).toMatchObject({ ok: true, input: { recurrence_rrule: null } });
    expect(formToInput(form, { ...ctx, recurrenceDirty: true })).toMatchObject({ input: { recurrence_rrule: "FREQ=DAILY" } });
    expect(formToInput(base(), { ...ctx, recurrenceDirty: true })).toMatchObject({ input: { recurrence_rrule: "" } });
  });
});

describe("Formular-Vorbelegung", () => {
  it("bildet ganztägige Bereiche inklusiv ab", () => {
    const form = formFromRange(allDayRange(new Date(2026, 5, 10), new Date(2026, 5, 12)), true);
    expect([form.startDate, form.endDate]).toEqual(["2026-06-10", "2026-06-12"]);
  });

  it("übernimmt Felder aus einem bestehenden Termin", () => {
    const form = formFromSummary({
      id: "1",
      title: "Meeting",
      location: "Büro",
      start_at: new Date(2026, 5, 10, 14, 30).toISOString(),
      end_at: new Date(2026, 5, 10, 15).toISOString(),
      is_all_day: false,
      timezone: "Europe/Berlin",
      status: "confirmed",
      category_id: null,
      is_recurring: true,
      description_md: "Notiz",
      color: "#DC2626",
      reminder_minutes: 10,
      series_id: "1",
      original_start_at: null,
      is_exception: false,
      recurrence_rrule: "FREQ=WEEKLY;BYDAY=WE",
      tags: [{ id: "t1", name: "team", color: null }],
    } as EventSummary);
    expect(form).toMatchObject({ title: "Meeting", startTime: "14:30", endTime: "15:00", reminder: 10, color: "#DC2626", tags: ["team"], categoryId: null });
    expect(form.recurrence).toMatchObject({ freq: "weekly", weekdays: ["WE"] });
  });

  it("schaltet Ganztägig mit sinnvollen Uhrzeiten um", () => {
    const form = toggleAllDay(base({ allDay: true, endDate: "2026-06-12" }), false);
    expect(form).toMatchObject({ allDay: false, startTime: "09:00", endTime: "10:00", endDate: "2026-06-10" });
  });
});
