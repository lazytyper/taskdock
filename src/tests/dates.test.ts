import { describe, expect, it } from "vitest";
import { buildMonthGrid, toLocalDateString, toLocalIsoWithOffset } from "../lib/utils/dates";

describe("buildMonthGrid", () => {
  const today = new Date(2026, 11, 1);

  it("beginnt am Montag und enthält 42 Tage", () => {
    const grid = buildMonthGrid(2026, 11, "monday", today);
    expect(grid).toHaveLength(42);
    expect(grid[0]!.date.getDay()).toBe(1);
    // 1. Dezember 2026 ist ein Dienstag → genau ein Vortag aus November.
    expect(toLocalDateString(grid[0]!.date)).toBe("2026-11-30");
    expect(grid[1]!.isToday).toBe(true);
  });

  it("beginnt am Sonntag, wenn konfiguriert", () => {
    const grid = buildMonthGrid(2026, 11, "sunday", today);
    expect(grid[0]!.date.getDay()).toBe(0);
    expect(toLocalDateString(grid[0]!.date)).toBe("2026-11-29");
    expect(grid.filter((d) => d.inMonth)).toHaveLength(31);
  });
});

describe("toLocalIsoWithOffset", () => {
  it("erzeugt RFC-3339 mit Offset", () => {
    expect(toLocalIsoWithOffset(new Date(2026, 0, 5, 9, 3, 7))).toMatch(
      /^2026-01-05T09:03:07[+-]\d{2}:\d{2}$/,
    );
  });
});
