import { describe, expect, it } from "vitest";
import { isoWeek, shiftAnchor, startOfWeek, visibleRange } from "../lib/utils/calendar-range";
import { toLocalDateString } from "../lib/utils/dates";

const iso = (d: Date) => toLocalDateString(d);

describe("visibleRange", () => {
  const anchor = new Date(2026, 5, 10); // Mittwoch

  it("liefert Tag, Woche, Monatsraster und Listenfenster", () => {
    expect(visibleRange("day", anchor, "monday").days).toHaveLength(1);
    const week = visibleRange("week", anchor, "monday");
    expect(week.days.map(iso)).toEqual(["2026-06-08", "2026-06-09", "2026-06-10", "2026-06-11", "2026-06-12", "2026-06-13", "2026-06-14"]);
    expect(iso(visibleRange("week", anchor, "sunday").start)).toBe("2026-06-07");
    const month = visibleRange("month", anchor, "monday");
    expect(month.days).toHaveLength(42);
    expect(iso(month.start)).toBe("2026-06-01");
    expect(iso(visibleRange("list", anchor, "monday").end)).toBe("2026-07-10");
  });

  it("endet exklusiv am Folgetag", () => {
    const r = visibleRange("day", anchor, "monday");
    expect(iso(r.end)).toBe("2026-06-11");
  });
});

describe("shiftAnchor", () => {
  it("springt tag-, wochen- und monatsweise", () => {
    expect(iso(shiftAnchor("day", new Date(2026, 5, 10), -1))).toBe("2026-06-09");
    expect(iso(shiftAnchor("week", new Date(2026, 5, 10), 1))).toBe("2026-06-17");
    expect(iso(shiftAnchor("list", new Date(2026, 5, 10), 1))).toBe("2026-07-10");
  });

  it("bleibt bei Monatssprüngen im Zielmonat", () => {
    expect(iso(shiftAnchor("month", new Date(2026, 0, 31), 1))).toBe("2026-02-28");
    expect(iso(shiftAnchor("month", new Date(2026, 2, 31), -1))).toBe("2026-02-28");
    expect(iso(shiftAnchor("month", new Date(2026, 11, 15), 1))).toBe("2027-01-15");
  });
});

describe("Kalenderwoche", () => {
  it("berechnet ISO-Wochen", () => {
    expect(isoWeek(new Date(2026, 0, 1))).toBe(1);
    expect(isoWeek(new Date(2026, 11, 31))).toBe(53);
    expect(isoWeek(new Date(2026, 5, 10))).toBe(24);
    expect(iso(startOfWeek(new Date(2026, 5, 14), "monday"))).toBe("2026-06-08");
  });
});
