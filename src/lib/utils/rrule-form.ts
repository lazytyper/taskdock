/** Abbildung zwischen dem Wiederholungs-Formular und RFC-5545-`RRULE`-Text. */

export const WEEKDAY_CODES = ["MO", "TU", "WE", "TH", "FR", "SA", "SU"] as const;
export type WeekdayCode = (typeof WEEKDAY_CODES)[number];

export type RecurrenceFreq = "none" | "hourly" | "daily" | "weekly" | "monthly" | "yearly" | "custom";
export type RecurrenceEnd = "never" | "count" | "until";

export interface RecurrenceDraft {
  freq: RecurrenceFreq;
  interval: number;
  weekdays: WeekdayCode[];
  ends: RecurrenceEnd;
  count: number;
  /** `YYYY-MM-DD` (inklusiv). */
  until: string;
  /** Regeln, die das Formular nicht abbildet, bleiben unverändert erhalten. */
  custom: string | null;
}

export function emptyRecurrence(): RecurrenceDraft {
  return { freq: "none", interval: 1, weekdays: [], ends: "never", count: 10, until: "", custom: null };
}

const FREQ_BY_NAME: Record<string, RecurrenceFreq> = {
  HOURLY: "hourly",
  DAILY: "daily",
  WEEKLY: "weekly",
  MONTHLY: "monthly",
  YEARLY: "yearly",
};

export function weekdayCodeOf(date: Date): WeekdayCode {
  return WEEKDAY_CODES[(date.getDay() + 6) % 7]!;
}

function parseUntil(value: string): string | null {
  const m = /^(\d{4})(\d{2})(\d{2})(?:T\d{6}Z?)?$/.exec(value);
  return m ? `${m[1]}-${m[2]}-${m[3]}` : null;
}

export function rruleToDraft(rule: string | null | undefined): RecurrenceDraft {
  const draft = emptyRecurrence();
  const text = rule?.trim();
  if (!text) return draft;
  const parts = new Map(
    text.split(";").map((p) => {
      const [k, ...v] = p.split("=");
      return [(k ?? "").toUpperCase(), v.join("=")] as const;
    }),
  );
  const custom = { ...draft, freq: "custom" as const, custom: text };
  const freq = FREQ_BY_NAME[parts.get("FREQ") ?? ""];
  if (!freq) return custom;

  const supported = new Set(["FREQ", "INTERVAL", "COUNT", "UNTIL", "BYDAY", "WKST"]);
  for (const key of parts.keys()) if (!supported.has(key)) return custom;
  if (parts.has("COUNT") && parts.has("UNTIL")) return custom;

  const interval = Number.parseInt(parts.get("INTERVAL") ?? "1", 10);
  if (!Number.isInteger(interval) || interval < 1) return custom;
  draft.freq = freq;
  draft.interval = interval;

  const byday = parts.get("BYDAY");
  if (byday) {
    const codes = byday.split(",");
    if (freq !== "weekly" || !codes.every((c): c is WeekdayCode => (WEEKDAY_CODES as readonly string[]).includes(c))) {
      return custom;
    }
    draft.weekdays = codes;
  }
  if (parts.has("COUNT")) {
    const count = Number.parseInt(parts.get("COUNT")!, 10);
    if (!Number.isInteger(count) || count < 1) return custom;
    draft.ends = "count";
    draft.count = count;
  }
  if (parts.has("UNTIL")) {
    const until = parseUntil(parts.get("UNTIL")!);
    if (!until) return custom;
    draft.ends = "until";
    draft.until = until;
  }
  return draft;
}

/** `null` = keine Wiederholung. `start` liefert den Standard-Wochentag für wöchentliche Regeln. */
export function draftToRrule(draft: RecurrenceDraft, start: Date): string | null {
  if (draft.freq === "none") return null;
  if (draft.freq === "custom") return draft.custom;
  const parts = [`FREQ=${draft.freq.toUpperCase()}`];
  const interval = Math.max(1, Math.floor(draft.interval) || 1);
  if (interval !== 1) parts.push(`INTERVAL=${interval}`);
  if (draft.freq === "weekly") {
    const days = draft.weekdays.length > 0 ? draft.weekdays : [weekdayCodeOf(start)];
    parts.push(`BYDAY=${WEEKDAY_CODES.filter((c) => days.includes(c)).join(",")}`);
  }
  if (draft.ends === "count") parts.push(`COUNT=${Math.max(1, Math.floor(draft.count) || 1)}`);
  if (draft.ends === "until" && /^\d{4}-\d{2}-\d{2}$/.test(draft.until)) {
    parts.push(`UNTIL=${draft.until.replaceAll("-", "")}`);
  }
  return parts.join(";");
}

export function sameRecurrence(a: RecurrenceDraft, b: RecurrenceDraft): boolean {
  return JSON.stringify(a) === JSON.stringify(b);
}
