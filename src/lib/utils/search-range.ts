import { addDays, startOfLocalDay, toUtcIso } from "./dates";

export const RANGE_PRESETS = ["any", "today", "7d", "30d", "365d", "custom"] as const;
export type RangePreset = (typeof RANGE_PRESETS)[number];

export interface DateRange {
  date_from: string | null;
  date_to: string | null;
}

function localDay(value: string): Date | null {
  const m = /^(\d{4})-(\d{2})-(\d{2})$/.exec(value);
  if (!m) return null;
  return new Date(Number(m[1]), Number(m[2]) - 1, Number(m[3]));
}

/**
 * Wandelt einen Zeitraum in UTC-Grenzen `[date_from, date_to)` um. Tage gelten in
 * lokaler Zeit; „letzte N Tage“ schließt den heutigen Tag ein. Bei
 * `custom` sind `from`/`to` inklusive Kalendertage (`YYYY-MM-DD`).
 */
export function rangeFor(preset: RangePreset, now: Date, from = "", to = ""): DateRange {
  const today = startOfLocalDay(now);
  const tomorrow = addDays(today, 1);
  const lastDays = (days: number): DateRange => ({
    date_from: toUtcIso(addDays(today, -(days - 1))),
    date_to: toUtcIso(tomorrow),
  });
  switch (preset) {
    case "any":
      return { date_from: null, date_to: null };
    case "today":
      return lastDays(1);
    case "7d":
      return lastDays(7);
    case "30d":
      return lastDays(30);
    case "365d":
      return lastDays(365);
    case "custom": {
      const start = localDay(from);
      const end = localDay(to);
      return {
        date_from: start ? toUtcIso(start) : null,
        date_to: end ? toUtcIso(addDays(end, 1)) : null,
      };
    }
  }
}

export interface MarkedPart {
  text: string;
  hit: boolean;
}

/** Zerlegt FTS5-Ausgaben mit den Markern \u0002 (Start) / \u0003 (Ende) in Text- und Trefferteile. */
export function markedParts(value: string): MarkedPart[] {
  const parts: MarkedPart[] = [];
  for (const [i, chunk] of value.split("\u0002").entries()) {
    if (i === 0) {
      if (chunk) parts.push({ text: chunk, hit: false });
      continue;
    }
    const end = chunk.indexOf("\u0003");
    const hit = end === -1 ? chunk : chunk.slice(0, end);
    const rest = end === -1 ? "" : chunk.slice(end + 1);
    if (hit) parts.push({ text: hit, hit: true });
    if (rest) parts.push({ text: rest, hit: false });
  }
  return parts;
}
