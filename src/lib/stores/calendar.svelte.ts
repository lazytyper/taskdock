import { commands, type EventScope, type EventSummary, type UpsertEventInput_Deserialize as UpsertEventInput } from "../bindings";
import { m } from "../i18n/index.svelte";
import { call, errorMessage, isTauri } from "../ipc/client";
import { onDomainChanged } from "../ipc/events";
import { startOfLocalDay, toUtcIso } from "../utils/dates";
import type { TimeRange } from "../utils/calendar-layout";
import { visibleRange, shiftAnchor, type CalendarMode } from "../utils/calendar-range";
import { browserTimeZone, formFromRange, formFromSummary, inputFromSummary, type EventForm } from "../utils/event-form";
import { settings } from "./settings.svelte";

export interface AnchorRect {
  left: number;
  top: number;
  right: number;
  bottom: number;
}

export interface EditorState {
  mode: "create" | "edit";
  /** Bestehender Termin bzw. Serieninstanz; `null` beim Anlegen. */
  event: EventSummary | null;
  form: EventForm;
  anchor: AnchorRect;
  /** Erhöht sich pro Öffnen, damit Komponenten ihren lokalen Zustand zurücksetzen. */
  key: number;
}

export interface PendingScope {
  kind: "edit" | "delete";
  event: EventSummary;
  /** „Nur dieser Termin“ anbieten (nicht bei geänderter Wiederholungsregel). */
  allowThis: boolean;
  run: (scope: EventScope) => Promise<void>;
}

export function isSeriesMember(event: Pick<EventSummary, "is_recurring" | "is_exception">): boolean {
  return event.is_recurring || event.is_exception;
}

export class CalendarStore {
  mode = $state<CalendarMode>("week");
  anchor = $state(startOfLocalDay(new Date()));
  events = $state<EventSummary[]>([]);
  loading = $state(false);
  error = $state<string | null>(null);
  editor = $state<EditorState | null>(null);
  pendingScope = $state<PendingScope | null>(null);
  highlightId = $state<string | null>(null);
  /** Kurzes Ergebnis von ICS-Import/-Export (Statuszeile in der Werkzeugleiste). */
  notice = $state<{ text: string; detail: string[] } | null>(null);

  readonly backendAvailable = isTauri();
  range = $derived(visibleRange(this.mode, this.anchor, settings.value.week_start));
  rangeKey = $derived(`${this.mode}|${this.range.start.getTime()}|${this.range.end.getTime()}`);

  #seq = 0;
  #editorKey = 0;
  #highlightTimer: ReturnType<typeof setTimeout> | null = null;

  start(): () => void {
    void this.reload();
    return onDomainChanged(["event"], () => void this.reload());
  }

  async reload(): Promise<void> {
    if (!this.backendAvailable) return;
    const seq = ++this.#seq;
    const { start, end } = this.range;
    this.loading = true;
    try {
      const events = await call(() => commands.listEventsInRange(toUtcIso(start), toUtcIso(end)));
      if (seq === this.#seq) {
        this.events = events;
        this.error = null;
      }
    } catch (err) {
      if (seq === this.#seq) this.error = errorMessage(err);
    } finally {
      if (seq === this.#seq) this.loading = false;
    }
  }

  setMode(mode: CalendarMode): void {
    this.mode = mode;
    this.closeEditor();
  }

  shift(delta: number): void {
    this.anchor = shiftAnchor(this.mode, this.anchor, delta);
    this.closeEditor();
  }

  goToday(): void {
    this.anchor = startOfLocalDay(new Date());
    this.closeEditor();
  }

  goToDay(day: Date, mode?: CalendarMode): void {
    this.anchor = startOfLocalDay(day);
    if (mode) this.mode = mode;
    this.closeEditor();
  }

  openCreate(range: TimeRange, allDay: boolean, anchor: AnchorRect): void {
    this.pendingScope = null;
    this.editor = { mode: "create", event: null, form: formFromRange(range, allDay), anchor, key: ++this.#editorKey };
  }

  openEdit(event: EventSummary, anchor: AnchorRect): void {
    this.pendingScope = null;
    this.editor = { mode: "edit", event, form: formFromSummary(event), anchor, key: ++this.#editorKey };
  }

  closeEditor(): void {
    this.editor = null;
  }

  timeZoneFor(event: EventSummary | null): string {
    return event?.timezone || browserTimeZone();
  }

  async create(input: UpsertEventInput): Promise<void> {
    await call(() => commands.createEvent(input));
    await this.reload();
  }

  async update(event: EventSummary, input: UpsertEventInput, scope: EventScope): Promise<void> {
    const occurrence = event.is_recurring ? event.start_at : null;
    await call(() => commands.updateEvent(event.id, input, scope, occurrence));
    await this.reload();
  }

  async remove(event: EventSummary, scope: EventScope): Promise<void> {
    const occurrence = event.is_recurring ? event.start_at : null;
    await call(() => commands.deleteEvent(event.id, scope, occurrence));
    await this.reload();
  }

  /** Verschiebt/ändert die Dauer; bei Serien wird zuerst der Geltungsbereich erfragt. */
  async applyRange(event: EventSummary, range: TimeRange): Promise<void> {
    await this.applyInput(event, inputFromSummary(event, range), range);
  }

  /** Inline-Umbenennen (Listenansicht); bei Serien mit Geltungsbereich-Rückfrage. */
  async rename(event: EventSummary, title: string): Promise<void> {
    const trimmed = title.trim();
    if (!trimmed || trimmed === event.title) return;
    await this.applyInput(event, { ...inputFromSummary(event, event), title: trimmed }, null, { title: trimmed });
  }

  async applyInput(
    event: EventSummary,
    input: UpsertEventInput,
    range: TimeRange | null,
    patch: Partial<EventSummary> = {},
  ): Promise<void> {
    if (isSeriesMember(event)) {
      this.pendingScope = {
        kind: "edit",
        event,
        allowThis: true,
        run: async (scope) => {
          await this.guard(() => this.update(event, input, scope));
        },
      };
      return;
    }
    const previous = this.events;
    this.events = this.events.map((e) => (e.id === event.id ? { ...e, ...range, ...patch } : e));
    const ok = await this.guard(() => this.update(event, input, "all"));
    if (!ok) this.events = previous;
  }

  async guard(action: () => Promise<void>): Promise<boolean> {
    try {
      await action();
      this.error = null;
      return true;
    } catch (err) {
      this.error = errorMessage(err);
      await this.reload();
      return false;
    }
  }

  async resolveScope(scope: EventScope | null): Promise<void> {
    const pending = this.pendingScope;
    this.pendingScope = null;
    if (pending && scope) await pending.run(scope);
  }

  async importIcs(): Promise<void> {
    try {
      const report = await call(() => commands.importIcsFile(false));
      if (!report) return;
      this.notice = {
        text: m.cal_import_done({ created: report.created + report.replaced, skipped: report.skipped }),
        detail: report.warnings,
      };
      await this.reload();
    } catch (err) {
      this.error = errorMessage(err);
    }
  }

  async exportIcs(): Promise<void> {
    try {
      const file = await call(() => commands.exportIcsFile());
      if (file) this.notice = { text: m.cal_export_done({ file }), detail: [] };
    } catch (err) {
      this.error = errorMessage(err);
    }
  }

  async revealEvent(id: string): Promise<void> {
    try {
      const detail = await call(() => commands.getEvent(id));
      this.goToDay(new Date(detail.start_at));
      this.highlightId = id;
      if (this.#highlightTimer) clearTimeout(this.#highlightTimer);
      this.#highlightTimer = setTimeout(() => (this.highlightId = null), 4000);
    } catch (err) {
      this.error = errorMessage(err);
    }
  }
}

export const calendar = new CalendarStore();
