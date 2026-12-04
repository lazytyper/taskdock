import { describe, expect, it } from "vitest";
import { draftToRrule, emptyRecurrence, rruleToDraft, weekdayCodeOf } from "../lib/utils/rrule-form";

const wednesday = new Date(2026, 5, 10);

describe("rruleToDraft", () => {
  it("liest einfache Regeln", () => {
    expect(rruleToDraft("FREQ=DAILY")).toMatchObject({ freq: "daily", interval: 1, ends: "never" });
    expect(rruleToDraft("FREQ=HOURLY;INTERVAL=2")).toMatchObject({ freq: "hourly", interval: 2, ends: "never" });
    expect(rruleToDraft("FREQ=WEEKLY;INTERVAL=2;BYDAY=MO,WE;COUNT=6")).toMatchObject({
      freq: "weekly",
      interval: 2,
      weekdays: ["MO", "WE"],
      ends: "count",
      count: 6,
    });
    expect(rruleToDraft("FREQ=MONTHLY;UNTIL=20261231")).toMatchObject({ freq: "monthly", ends: "until", until: "2026-12-31" });
    expect(rruleToDraft("FREQ=YEARLY;UNTIL=20261231T225959Z").until).toBe("2026-12-31");
  });

  it("behält nicht abbildbare Regeln unverändert (custom)", () => {
    for (const rule of ["FREQ=MONTHLY;BYDAY=1MO", "FREQ=WEEKLY;BYMONTH=3", "FREQ=DAILY;COUNT=3;UNTIL=20260101", "FREQ=HOURLY;BYDAY=MO"]) {
      const draft = rruleToDraft(rule);
      expect(draft.freq).toBe("custom");
      expect(draftToRrule(draft, wednesday)).toBe(rule);
    }
  });

  it("liefert für leere Eingaben keine Wiederholung", () => {
    expect(rruleToDraft(null)).toEqual(emptyRecurrence());
    expect(draftToRrule(rruleToDraft(""), wednesday)).toBeNull();
  });
});

describe("draftToRrule", () => {
  it("erzeugt kanonische Regeln", () => {
    expect(draftToRrule({ ...emptyRecurrence(), freq: "daily" }, wednesday)).toBe("FREQ=DAILY");
    expect(draftToRrule({ ...emptyRecurrence(), freq: "hourly", interval: 3 }, wednesday)).toBe("FREQ=HOURLY;INTERVAL=3");
    expect(draftToRrule({ ...emptyRecurrence(), freq: "weekly", interval: 2, weekdays: ["FR", "MO"] }, wednesday)).toBe(
      "FREQ=WEEKLY;INTERVAL=2;BYDAY=MO,FR",
    );
    expect(draftToRrule({ ...emptyRecurrence(), freq: "yearly", ends: "count", count: 5 }, wednesday)).toBe("FREQ=YEARLY;COUNT=5");
    expect(draftToRrule({ ...emptyRecurrence(), freq: "daily", ends: "until", until: "2026-12-24" }, wednesday)).toBe(
      "FREQ=DAILY;UNTIL=20261224",
    );
  });

  it("nimmt für wöchentliche Regeln ohne Auswahl den Wochentag des Starts", () => {
    expect(weekdayCodeOf(wednesday)).toBe("WE");
    expect(draftToRrule({ ...emptyRecurrence(), freq: "weekly" }, wednesday)).toBe("FREQ=WEEKLY;BYDAY=WE");
    expect(weekdayCodeOf(new Date(2026, 5, 14))).toBe("SU");
  });

  it("korrigiert ungültige Zahlen", () => {
    expect(draftToRrule({ ...emptyRecurrence(), freq: "daily", interval: 0, ends: "count", count: -3 }, wednesday)).toBe(
      "FREQ=DAILY;COUNT=1",
    );
  });
});
