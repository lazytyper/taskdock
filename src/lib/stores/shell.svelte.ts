import type { ItemType } from "../bindings";
import type { TaskFilterId } from "../utils/taskFilters";
import { captureStore } from "./capture.svelte";

export const VIEWS = ["today", "tasks", "events", "calendar", "notes", "links", "search", "archive", "settings"] as const;
export type ViewId = (typeof VIEWS)[number];

/** Nav-Bereich → Capture-Typ-Tab (nur passende Paare). */
export const CAPTURE_TYPE_BY_VIEW: Partial<Record<ViewId, ItemType>> = {
  tasks: "task",
  events: "event",
  calendar: "event",
  notes: "note",
  links: "link",
};

export function captureTypeForView(view: ViewId): ItemType | null {
  return CAPTURE_TYPE_BY_VIEW[view] ?? null;
}

export class ShellStore {
  view = $state<ViewId>("today");
  /** Vorbelegung für die Suchansicht, z. B. aus der Eingabezeile. */
  searchQuery = $state("");
  /** Einmalige Vorbelegung des Aufgaben-Filters (z. B. Sprung von Heute → Erledigt). */
  #pendingTasksFilter: TaskFilterId | null = null;

  navigate(view: ViewId): void {
    this.view = view;
    const type = captureTypeForView(view);
    if (type) captureStore.setTypeOverride(type);
  }

  /** Öffnet die Aufgabenansicht mit gesetztem Filter. */
  openTasks(filter: TaskFilterId): void {
    this.#pendingTasksFilter = filter;
    this.navigate("tasks");
  }

  takeTasksFilter(): TaskFilterId | null {
    const filter = this.#pendingTasksFilter;
    this.#pendingTasksFilter = null;
    return filter;
  }
}

export const shell = new ShellStore();
