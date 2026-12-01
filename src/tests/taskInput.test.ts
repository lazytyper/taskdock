import { describe, expect, it } from "vitest";
import type { TaskDetail } from "../lib/utils/taskTypes";
import {
  dueTimeOf,
  emptyTaskInput,
  inputFromDetail,
  presetOfRecurrence,
  recurrenceFromPreset,
  reminderOffsetsOf,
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
      recurrence: null,
    });
  });

  it("lässt leere Werte als null stehen", () => {
    const input = inputFromDetail(detail());
    expect(input.description_md).toBeNull();
    expect(input.priority).toBeNull();
    expect(input.due_time).toBeNull();
  });
});

describe("dueTimeOf / reminderOffsetsOf", () => {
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
});

describe("Wiederholungs-Voreinstellungen", () => {
  it("erzeugt und erkennt Regeln", () => {
    expect(recurrenceFromPreset("none", null)).toBeNull();
    // 2. Dezember 2026 ist ein Mittwoch.
    const weekly = recurrenceFromPreset("weekly", "2026-12-02");
    expect(weekly?.spec).toEqual({ frequency: "weekly", interval: 1, by_weekday: ["WE"], by_monthday: null });
    expect(presetOfRecurrence(weekly, "2026-12-02")).toBe("weekly");
    expect(presetOfRecurrence(recurrenceFromPreset("biweekly", "2026-12-02"), "2026-12-02")).toBe("biweekly");
    expect(presetOfRecurrence(null, null)).toBe("none");
    const custom = { ...weekly!, spec: { ...weekly!.spec, interval: 3 } };
    expect(presetOfRecurrence(custom, "2026-12-02")).toBeNull();
  });
});

describe("emptyTaskInput", () => {
  it("setzt Titel und Zeitzone", () => {
    const input = emptyTaskInput("Neu");
    expect(input.title).toBe("Neu");
    expect(input.timezone).toBeTruthy();
    expect(input.tags).toEqual([]);
  });
});
