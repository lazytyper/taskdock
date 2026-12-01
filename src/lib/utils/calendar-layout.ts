import type { EventSummary } from "../bindings";
import { addDays, startOfLocalDay, toLocalDateString } from "./dates";

export const MINUTES_PER_DAY = 24 * 60;
export const SNAP_MINUTES = 15;
export const MIN_EVENT_MINUTES = 15;

export function snap(minutes: number, step = SNAP_MINUTES): number {
  return Math.round(minutes / step) * step;
}

export function clamp(value: number, min: number, max: number): number {
  return Math.min(max, Math.max(min, value));
}

/** Ein Termin (oder Teil eines mehrtägigen Termins) innerhalb eines Kalendertags, in Wandzeit-Minuten. */
export interface DaySegment {
  event: EventSummary;
  day: string;
  startMin: number;
  endMin: number;
  continuesBefore: boolean;
  continuesAfter: boolean;
}

export interface PositionedSegment extends DaySegment {
  column: number;
  columns: number;
}

function minutesOfDay(d: Date): number {
  return d.getHours() * 60 + d.getMinutes();
}

export interface DayContent {
  allDay: EventSummary[];
  timed: DaySegment[];
}

/** Teilt Termine auf einen lokalen Kalendertag auf (ganztägig getrennt von zeitgebunden). */
export function segmentsForDay(events: readonly EventSummary[], day: Date): DayContent {
  const dayStart = startOfLocalDay(day);
  const dayEnd = addDays(dayStart, 1);
  const key = toLocalDateString(dayStart);
  const allDay: EventSummary[] = [];
  const timed: DaySegment[] = [];
  for (const event of events) {
    const start = new Date(event.start_at);
    const end = new Date(event.end_at);
    if (event.is_all_day) {
      if (start < dayEnd && end > dayStart) allDay.push(event);
      continue;
    }
    const zeroLength = end.getTime() <= start.getTime();
    if (start >= dayEnd || (zeroLength ? start < dayStart : end <= dayStart)) continue;
    const continuesBefore = start < dayStart;
    const continuesAfter = end > dayEnd;
    const startMin = continuesBefore ? 0 : minutesOfDay(start);
    let endMin = continuesAfter || end.getTime() === dayEnd.getTime() ? MINUTES_PER_DAY : minutesOfDay(end);
    endMin = clamp(Math.max(endMin, startMin + MIN_EVENT_MINUTES), 0, MINUTES_PER_DAY);
    timed.push({ event, day: key, startMin: Math.min(startMin, endMin - MIN_EVENT_MINUTES), endMin, continuesBefore, continuesAfter });
  }
  timed.sort((a, b) => a.startMin - b.startMin || b.endMin - a.endMin || a.event.id.localeCompare(b.event.id));
  return { allDay, timed };
}

/**
 * Verteilt überlappende Segmente auf Spalten: Segmente, die sich (transitiv) überlappen,
 * bilden einen Cluster mit gemeinsamer Spaltenzahl.
 */
export function layoutOverlaps(segments: readonly DaySegment[]): PositionedSegment[] {
  const sorted = [...segments].sort((a, b) => a.startMin - b.startMin || b.endMin - a.endMin);
  const result: PositionedSegment[] = [];
  let cluster: PositionedSegment[] = [];
  let columnEnds: number[] = [];
  let clusterEnd = -1;

  const flush = () => {
    for (const item of cluster) item.columns = columnEnds.length;
    result.push(...cluster);
    cluster = [];
    columnEnds = [];
    clusterEnd = -1;
  };

  for (const segment of sorted) {
    if (cluster.length > 0 && segment.startMin >= clusterEnd) flush();
    let column = columnEnds.findIndex((end) => end <= segment.startMin);
    if (column === -1) {
      column = columnEnds.length;
      columnEnds.push(segment.endMin);
    } else {
      columnEnds[column] = segment.endMin;
    }
    cluster.push({ ...segment, column, columns: 1 });
    clusterEnd = Math.max(clusterEnd, segment.endMin);
  }
  flush();
  return result;
}

export interface TimeRange {
  start_at: string;
  end_at: string;
}

/** Verschiebt einen Termin um ganze Tage (Wandzeit) und Minuten; die Dauer bleibt erhalten. */
export function moveRange(event: Pick<EventSummary, "start_at" | "end_at" | "is_all_day">, deltaDays: number, deltaMinutes: number): TimeRange {
  const start = new Date(event.start_at);
  const end = new Date(event.end_at);
  const duration = end.getTime() - start.getTime();
  const nextStart = new Date(start);
  nextStart.setDate(nextStart.getDate() + deltaDays);
  if (event.is_all_day) {
    const nextEnd = new Date(end);
    nextEnd.setDate(nextEnd.getDate() + deltaDays);
    return { start_at: nextStart.toISOString(), end_at: nextEnd.toISOString() };
  }
  nextStart.setMinutes(nextStart.getMinutes() + deltaMinutes);
  return { start_at: nextStart.toISOString(), end_at: new Date(nextStart.getTime() + duration).toISOString() };
}

/** Ändert das Ende eines zeitgebundenen Termins; mindestens `MIN_EVENT_MINUTES` Dauer. */
export function resizeRange(event: Pick<EventSummary, "start_at" | "end_at">, deltaMinutes: number): TimeRange {
  const start = new Date(event.start_at);
  const end = new Date(event.end_at);
  end.setMinutes(end.getMinutes() + deltaMinutes);
  const minEnd = new Date(start);
  minEnd.setMinutes(minEnd.getMinutes() + MIN_EVENT_MINUTES);
  return { start_at: event.start_at, end_at: (end < minEnd ? minEnd : end).toISOString() };
}

/** Zeitraum für einen neuen Termin am Tag `day` zwischen zwei Wandzeit-Minuten (sortiert, mind. 15 min). */
export function rangeFromMinutes(day: Date, fromMin: number, toMin: number): TimeRange {
  const a = clamp(snap(Math.min(fromMin, toMin)), 0, MINUTES_PER_DAY - MIN_EVENT_MINUTES);
  let b = clamp(snap(Math.max(fromMin, toMin)), 0, MINUTES_PER_DAY);
  if (b - a < MIN_EVENT_MINUTES) b = Math.min(MINUTES_PER_DAY, a + 60);
  const base = startOfLocalDay(day);
  const start = new Date(base);
  start.setMinutes(a);
  const end = new Date(base);
  end.setMinutes(b);
  return { start_at: start.toISOString(), end_at: end.toISOString() };
}

/** Ganztägiger Bereich (exklusives Ende) für die Tage `first` … `last`. */
export function allDayRange(first: Date, last: Date = first): TimeRange {
  const [a, b] = first <= last ? [first, last] : [last, first];
  return { start_at: startOfLocalDay(a).toISOString(), end_at: addDays(startOfLocalDay(b), 1).toISOString() };
}

/** Ganztägig: letzter belegter Tag (das gespeicherte Ende ist exklusiv). */
export function lastAllDayDate(event: Pick<EventSummary, "start_at" | "end_at">): Date {
  const end = addDays(startOfLocalDay(new Date(event.end_at)), -1);
  const start = startOfLocalDay(new Date(event.start_at));
  return end < start ? start : end;
}
