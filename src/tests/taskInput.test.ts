import { describe, expect, it } from "vitest";
import type { TaskDetail } from "../lib/utils/taskTypes";
import {
  absoluteReminderOf,
  dueTimeOf,
  emptyTaskInput,
  inputFromDetail,
  presetOfRecurrence,
  recurrenceFromManual,
  recurrenceFromPreset,
  reminderOffsetsOf,
  unitOfRecurrence,
  weekdayCodeOfDate,
} from "../lib/utils/taskInput";

function detail(overrides: Partial<TaskDetail> = {}): TaskDetail {
  return {
    id: "1",
    title: "Bericht",
    description_md: "",
    status: "open",
    priority: 0,
    category: null,
    scheduled_date: null,
    due_at: null,
    due_is_all_day: true,
    estimated_minutes: null,
    pinned: false,
    sort_order: 0,
    completed_at: null,
    created_at: "x",
    updated_at: "x",
    tags: [],
    subtasks: [],
    reminders: [],
    recurrence: null,
    ...overrides,
  };
}

describe("inputFromDetail", () => {
  it("überträgt den vollständigen Zustand", () => {
    const due = new Date(2026, 11, 2, 14, 30).toISOString();
    const input = inputFromDetail(
      detail({
        description_md: "Text",
        priority: 2,
        category: { id: "c", name: "Arbeit", color: "#3B82F6" },
        tags: [{ id: "t", name: "eilig", color: null }],
        scheduled_date: "2026-12-02",
        due_at: due,
        due_is_all_day: false,
        pinned: true,
      }),
    );
    expect(input).toMatchObject({
      title: "Bericht",
      description_md: "Text",
      priority: 2,
      category_name: "Arbeit",
      tags: ["eilig"],
      scheduled_date: "2026-12-02",
      due_time: "14:30",
      pinned: true,
      reminder_date: null,
      reminder_time: null,
      recurrence: null,
    });
  });

  it("lässt leere Werte als null stehen", () => {
    const input = inputFromDetail(detail());
    expect(input.description_md).toBeNull();
    expect(input.priority).toBeNull();
    expect(input.due_time).toBeNull();
  });

  it("übernimmt absolute Erinnerungen", () => {
    const trigger = new Date(2026, 11, 10, 18, 30).toISOString();
    const input = inputFromDetail(
      detail({
        reminders: [{ id: "r", trigger_at: trigger, offset_minutes: null, status: "pending" }],
      }),
    );
    expect(input.reminder_date).toBe("2026-12-10");
    expect(input.reminder_time).toBe("18:30");
    expect(input.reminder_offsets).toEqual([]);
  });
});

describe("dueTimeOf / reminderOffsetsOf / absoluteReminderOf", () => {
  it("liefert nur bei Aufgaben mit Uhrzeit eine Zeit", () => {
    expect(dueTimeOf({ due_at: null, due_is_all_day: true })).toBeNull();
    expect(dueTimeOf({ due_at: new Date(2026, 11, 2, 7, 5).toISOString(), due_is_all_day: false })).toBe("07:05");
  });

  it("wandelt offene Erinnerungen in positive Vorlaufzeiten", () => {
    const reminders = [
      { id: "a", trigger_at: "x", offset_minutes: -15, status: "pending" },
      { id: "b", trigger_at: "x", offset_minutes: -60, status: "fired" },
      { id: "c", trigger_at: "x", offset_minutes: null, status: "pending" },
      { id: "d", trigger_at: "x", offset_minutes: 0, status: "pending" },
    ];
    expect(reminderOffsetsOf({ reminders })).toEqual([15, 0]);
  });

  it("erkennt absolute Erinnerungen", () => {
    const trigger = new Date(2026, 11, 10, 9, 0).toISOString();
    expect(
      absoluteReminderOf({
        reminders: [{ id: "a", trigger_at: trigger, offset_minutes: null, status: "pending" }],
      }),
    ).toEqual({ date: "2026-12-10", time: "09:00" });
    expect(
      absoluteReminderOf({
        reminders: [{ id: "a", trigger_at: trigger, offset_minutes: -15, status: "pending" }],
      }),
    ).toBeNull();
  });
});

describe("Wiederholungs-Voreinstellungen", () => {
  it("erzeugt und erkennt Regeln", () => {
    expect(recurrenceFromPreset("none", null)).toBeNull();
    expect(recurrenceFromPreset("manual", null)).toBeNull();
    // 2. Dezember 2026 ist ein Mittwoch.
    const weekly = recurrenceFromPreset("weekly", "2026-12-02");
    expect(weekly?.spec).toEqual({ frequency: "weekly", interval: 1, by_weekday: ["WE"], by_monthday: null });
    expect(presetOfRecurrence(weekly, "2026-12-02")).toBe("weekly");
    expect(presetOfRecurrence(recurrenceFromPreset("biweekly", "2026-12-02"), "2026-12-02")).toBe("biweekly");
    expect(presetOfRecurrence(null, null)).toBe("none");
    const custom = { ...weekly!, spec: { ...weekly!.spec, interval: 3 } };
    expect(presetOfRecurrence(custom, "2026-12-02")).toBeNull();
  });

  it("erzeugt stündliche und manuelle Regeln", () => {
    const hourly = recurrenceFromPreset("hourly", "2026-12-02");
    expect(hourly?.spec).toEqual({ frequency: "hourly", interval: 1, by_weekday: [], by_monthday: null });
    expect(presetOfRecurrence(hourly, "2026-12-02")).toBe("hourly");
    const everyTwoHours = recurrenceFromManual("hourly", 2, null);
    expect(everyTwoHours.spec).toEqual({ frequency: "hourly", interval: 2, by_weekday: [], by_monthday: null });
    expect(presetOfRecurrence(everyTwoHours, null)).toBeNull();
    expect(unitOfRecurrence(everyTwoHours)).toBe("hourly");
    const everyThreeDays = recurrenceFromManual("daily", 3, null);
    expect(everyThreeDays.spec.interval).toBe(3);
    expect(everyThreeDays.spec.frequency).toBe("daily");
  });

  it("erlaubt explizite Wochentage (jeden Montag)", () => {
    const monday = recurrenceFromPreset("weekly", "2026-12-02", ["MO"]);
    expect(monday?.spec.by_weekday).toEqual(["MO"]);
    expect(presetOfRecurrence(monday, "2026-12-02")).toBe("weekly");
    expect(weekdayCodeOfDate("2026-12-07")).toBe("MO");
  });
});

describe("emptyTaskInput", () => {
  it("setzt Titel und Zeitzone", () => {
    const input = emptyTaskInput("Neu");
    expect(input.title).toBe("Neu");
    expect(input.timezone).toBeTruthy();
    expect(input.tags).toEqual([]);
    expect(input.reminder_date).toBeNull();
  });
});
