import { describe, expect, it } from "vitest";
import type { TaskSummary } from "../lib/utils/taskTypes";
import {
  completedDay,
  countByFilter,
  endOfWeek,
  filterTasks,
  isCompletedOnDay,
  isOverdue,
  taskDay,
} from "../lib/utils/taskFilters";

// Dienstag, 1. Dezember 2026, 10:00 Uhr (lokale Zeit)
const now = new Date(2026, 11, 1, 10, 0, 0);

function task(overrides: Partial<TaskSummary>): TaskSummary {
  return {
    id: crypto.randomUUID(),
    title: "T",
    status: "open",
    priority: 0,
    category_id: null,
    category: null,
    tags: [],
    scheduled_date: null,
    due_at: null,
    due_is_all_day: true,
    pinned: false,
    sort_order: 0,
    is_recurring: false,
    has_description: false,
    subtasks_done: 0,
    subtasks_total: 0,
    completed_at: null,
    updated_at: "2026-12-01T09:00:00.000Z",
    ...overrides,
  };
}

describe("isOverdue", () => {
  it("behandelt Tage vor heute als überfällig, heute aber nicht", () => {
    expect(isOverdue(task({ scheduled_date: "2026-11-30" }), now)).toBe(true);
    expect(isOverdue(task({ scheduled_date: "2026-12-01" }), now)).toBe(false);
  });

  it("vergleicht bei Aufgaben mit Uhrzeit den Zeitpunkt", () => {
    const past = new Date(2026, 11, 1, 9, 0).toISOString();
    const future = new Date(2026, 11, 1, 11, 0).toISOString();
    expect(isOverdue(task({ scheduled_date: "2026-12-01", due_at: past, due_is_all_day: false }), now)).toBe(true);
    expect(isOverdue(task({ scheduled_date: "2026-12-01", due_at: future, due_is_all_day: false }), now)).toBe(false);
  });

  it("ignoriert erledigte Aufgaben und solche ohne Termin", () => {
    expect(isOverdue(task({ status: "done", scheduled_date: "2026-11-01" }), now)).toBe(false);
    expect(isOverdue(task({}), now)).toBe(false);
  });
});

describe("taskDay", () => {
  it("bevorzugt den geplanten Tag und fällt sonst auf die Fälligkeit zurück", () => {
    expect(taskDay({ scheduled_date: "2026-12-05", due_at: null })).toBe("2026-12-05");
    const due = new Date(2026, 11, 9, 8, 30).toISOString();
    expect(taskDay({ scheduled_date: null, due_at: due })).toBe("2026-12-09");
    expect(taskDay({ scheduled_date: null, due_at: null })).toBeNull();
  });
});

describe("isCompletedOnDay", () => {
  it("erkennt Erledigungen am lokalen Kalendertag", () => {
    const doneToday = task({
      status: "done",
      completed_at: new Date(2026, 11, 1, 9, 30).toISOString(),
    });
    const doneYesterday = task({
      status: "canceled",
      completed_at: new Date(2026, 10, 30, 22, 0).toISOString(),
    });
    expect(completedDay(doneToday)).toBe("2026-12-01");
    expect(isCompletedOnDay(doneToday, "2026-12-01")).toBe(true);
    expect(isCompletedOnDay(doneYesterday, "2026-12-01")).toBe(false);
    expect(isCompletedOnDay(task({ status: "open" }), "2026-12-01")).toBe(false);
  });
});

describe("endOfWeek", () => {
  it("liefert Sonntag bzw. Samstag der laufenden Woche", () => {
    expect(endOfWeek(now, "monday").getDate()).toBe(6);
    expect(endOfWeek(now, "sunday").getDate()).toBe(5);
    expect(endOfWeek(new Date(2026, 11, 6), "monday").getDate()).toBe(6);
  });
});

describe("filterTasks", () => {
  const tasks = [
    task({ title: "überfällig", scheduled_date: "2026-11-29" }),
    task({ title: "heute", scheduled_date: "2026-12-01" }),
    task({ title: "morgen", scheduled_date: "2026-12-02" }),
    task({ title: "freitag", scheduled_date: "2026-12-04", priority: 3 }),
    task({ title: "nächste woche", scheduled_date: "2026-12-08" }),
    task({ title: "ohne" }),
    task({ title: "erledigt A", status: "done", completed_at: "2026-11-30T10:00:00.000Z" }),
    task({ title: "erledigt B", status: "canceled", completed_at: "2026-12-01T08:00:00.000Z" }),
  ];
  const titles = (filter: Parameters<typeof filterTasks>[1]) =>
    filterTasks(tasks, filter, now, "monday").map((t) => t.title);

  it("wendet jeden Filter an", () => {
    expect(titles("all")).toEqual(["überfällig", "heute", "morgen", "freitag", "nächste woche", "ohne"]);
    expect(titles("today")).toEqual(["heute"]);
    expect(titles("tomorrow")).toEqual(["morgen"]);
    expect(titles("week")).toEqual(["heute", "morgen", "freitag"]);
    expect(titles("overdue")).toEqual(["überfällig"]);
    expect(titles("no_date")).toEqual(["ohne"]);
    expect(titles("high")).toEqual(["freitag"]);
  });

  it("zeigt erledigte Aufgaben zuletzt erledigt zuerst", () => {
    expect(titles("done")).toEqual(["erledigt B", "erledigt A"]);
  });

  it("zählt pro Filter", () => {
    const counts = countByFilter(tasks, now, "monday");
    expect(counts).toMatchObject({ all: 6, today: 1, overdue: 1, done: 2, high: 1 });
  });
});
