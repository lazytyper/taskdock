import { describe, expect, it } from "vitest";
import type { EventSummary } from "../lib/bindings";
import {
  allDayRange,
  lastAllDayDate,
  layoutOverlaps,
  moveRange,
  rangeFromMinutes,
  resizeRange,
  segmentsForDay,
  snap,
} from "../lib/utils/calendar-layout";

function ev(id: string, start: Date, end: Date, extra: Partial<EventSummary> = {}): EventSummary {
  return {
    id,
    title: id,
    location: "",
    start_at: start.toISOString(),
    end_at: end.toISOString(),
    is_all_day: false,
    timezone: "Europe/Berlin",
    status: "confirmed",
    category_id: null,
    is_recurring: false,
    description_md: "",
    color: null,
    reminder_minutes: null,
    series_id: null,
    original_start_at: null,
    is_exception: false,
    recurrence_rrule: null,
    ...extra,
  } as EventSummary;
}

const day = new Date(2026, 5, 10);
const at = (h: number, m = 0, d = 10) => new Date(2026, 5, d, h, m);

describe("snap", () => {
  it("rundet auf 15 Minuten", () => {
    expect(snap(7)).toBe(0);
    expect(snap(8)).toBe(15);
    expect(snap(62)).toBe(60);
  });
});

describe("segmentsForDay", () => {
  it("trennt ganztägige und zeitgebundene Termine", () => {
    const events = [
      ev("a", at(9), at(10)),
      ev("b", new Date(2026, 5, 10), new Date(2026, 5, 11), { is_all_day: true }),
      ev("c", at(9, 0, 11), at(10, 0, 11)),
    ];
    const { allDay, timed } = segmentsForDay(events, day);
    expect(allDay.map((e) => e.id)).toEqual(["b"]);
    expect(timed.map((s) => [s.event.id, s.startMin, s.endMin])).toEqual([["a", 540, 600]]);
  });

  it("schneidet mehrtägige Termine an Tagesgrenzen", () => {
    const e = ev("n", at(22), at(2, 0, 11));
    const first = segmentsForDay([e], day).timed[0]!;
    expect([first.startMin, first.endMin, first.continuesAfter, first.continuesBefore]).toEqual([1320, 1440, true, false]);
    const second = segmentsForDay([e], new Date(2026, 5, 11)).timed[0]!;
    expect([second.startMin, second.endMin, second.continuesBefore]).toEqual([0, 120, true]);
  });

  it("zeigt Termine ohne Dauer mit Mindesthöhe und endet nicht am Folgetag", () => {
    const seg = segmentsForDay([ev("z", at(12), at(12))], day).timed[0]!;
    expect(seg.endMin - seg.startMin).toBe(15);
    expect(segmentsForDay([ev("m", at(23, 55), at(23, 55))], day).timed[0]!.endMin).toBe(1440);
    expect(segmentsForDay([ev("m", at(22), at(0, 0, 11))], new Date(2026, 5, 11)).timed).toHaveLength(0);
  });

  it("ordnet mehrtägige Ganztagstermine jedem berührten Tag zu", () => {
    const e = ev("g", new Date(2026, 5, 9), new Date(2026, 5, 12), { is_all_day: true });
    for (const d of [9, 10, 11]) expect(segmentsForDay([e], new Date(2026, 5, d)).allDay).toHaveLength(1);
    expect(segmentsForDay([e], new Date(2026, 5, 12)).allDay).toHaveLength(0);
  });
});

describe("layoutOverlaps", () => {
  const seg = (id: string, a: number, b: number) => segmentsForDay([ev(id, at(0, a), at(0, b))], day).timed[0]!;

  it("legt sich überlappende Termine nebeneinander", () => {
    const out = layoutOverlaps([seg("a", 540, 660), seg("b", 600, 720), seg("c", 700, 760)]);
    const byId = Object.fromEntries(out.map((s) => [s.event.id, [s.column, s.columns]]));
    expect(byId).toEqual({ a: [0, 2], b: [1, 2], c: [0, 2] });
  });

  it("trennt unabhängige Cluster", () => {
    const out = layoutOverlaps([seg("a", 60, 120), seg("b", 120, 180), seg("c", 300, 360)]);
    expect(out.every((s) => s.column === 0 && s.columns === 1)).toBe(true);
  });
});

describe("moveRange / resizeRange", () => {
  it("verschiebt unter Beibehaltung der Dauer", () => {
    const e = ev("a", at(9), at(10, 30));
    const moved = moveRange(e, 1, 45);
    expect(new Date(moved.start_at)).toEqual(at(9, 45, 11));
    expect(new Date(moved.end_at)).toEqual(at(11, 15, 11));
  });

  it("verschiebt ganztägige Termine nur um Tage", () => {
    const e = ev("a", new Date(2026, 5, 10), new Date(2026, 5, 12), { is_all_day: true });
    const moved = moveRange(e, 3, 90);
    expect(new Date(moved.start_at)).toEqual(new Date(2026, 5, 13));
    expect(new Date(moved.end_at)).toEqual(new Date(2026, 5, 15));
  });

  it("ändert die Dauer mit Mindestlänge", () => {
    const e = ev("a", at(9), at(10));
    expect(new Date(resizeRange(e, 30).end_at)).toEqual(at(10, 30));
    expect(new Date(resizeRange(e, -120).end_at)).toEqual(at(9, 15));
  });
});

describe("Bereiche für neue Termine", () => {
  it("rastet ein und sortiert", () => {
    const r = rangeFromMinutes(day, 605, 545);
    expect(new Date(r.start_at)).toEqual(at(9, 0));
    expect(new Date(r.end_at)).toEqual(at(10, 0));
  });

  it("nimmt bei einem Klick eine Stunde", () => {
    const r = rangeFromMinutes(day, 600, 600);
    expect(new Date(r.end_at)).toEqual(at(11));
  });

  it("bildet ganztägige Bereiche mit exklusivem Ende", () => {
    const r = allDayRange(new Date(2026, 5, 12), new Date(2026, 5, 10));
    expect(new Date(r.start_at)).toEqual(new Date(2026, 5, 10));
    expect(new Date(r.end_at)).toEqual(new Date(2026, 5, 13));
    expect(lastAllDayDate(r)).toEqual(new Date(2026, 5, 12));
  });
});
